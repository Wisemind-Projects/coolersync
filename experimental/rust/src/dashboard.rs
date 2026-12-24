// SPDX-License-Identifier: MPL-2.0
//! Rust dashboard and offscreen benchmark share the same double-buffered painter.
mod application;
mod dialogs;
mod frame;
mod paint;
mod polling;
mod popup;
mod reports;
#[cfg(test)]
mod tests;
mod tips;
mod tray;
mod worker;
pub use application::{check_default_tray, launch, measure_tray, TrayFrame};
pub use polling::{measure_provider, probe_compat};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};

type Sample = ([Option<u32>; 8], [bool; 8]);
type Handle = *mut c_void;
const WIDTH: i32 = 876;
const HEIGHT: i32 = 480;
const TIMER: usize = 1;
const WM_TIMER: u32 = 0x113;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Key {
    Settings,
    Language,
    Minimize,
    Maximize,
    Hide,
    Fan(usize),
    Send,
    Details,
    Resolve,
    Selector(usize),
    Export,
    Startup,
}

#[derive(Default, Clone)]
struct View {
    pt: bool,
    settings: bool,
    details: bool,
    maximized: bool,
    hover: Option<Key>,
    focus: Option<Key>,
    values: crate::Values,
    watts: Option<f64>,
    history: Vec<(f32, crate::Values)>,
    processor: String,
    graphics: String,
    motherboard: String,
    fan_names: [String; 2],
    fan_rpm: [Option<u32>; 2],
    channel: usize,
    enabled: bool,
    ready: bool,
    active: bool,
    live: bool,
    pending: Option<usize>,
    needs_choice: [bool; 4],
    current: [String; 6],
    status: String,
    display: String,
    display_state: String,
    sensor_status: String,
    frame: String,
    last_sent: String,
    note: String,
}

thread_local! {
    static VIEW:RefCell<View>=RefCell::new(View::default());
    static COPIED: Cell<bool> = const { Cell::new(false) };
}

fn dimensions(hwnd: Handle) -> (i32, i32) {
    let mut r = Rect::default();
    // SAFETY: r has the Win32 RECT layout.
    unsafe {
        GetClientRect(hwnd, &mut r);
    }
    (r.2, r.3)
}

fn repaint(hwnd: Handle) {
    // SAFETY: repaint requests are made solely by this window's owning thread.
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            InvalidateRect(hwnd, null(), 0);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn icon() -> Handle {
    let ico = include_bytes!("../../../Source/app/assets/CoolerSync-Icon.ico");
    // Each ICO directory entry gives the size and offset of a single image.
    for entry in ico[6..]
        .as_chunks::<16>()
        .0
        .iter()
        .take(u16::from_le_bytes([ico[4], ico[5]]) as usize)
    {
        if entry[..2] == [32, 32] {
            let len = u32::from_le_bytes(entry[8..12].try_into().unwrap());
            let start = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
            if let Some(data) = ico.get(start..start + len as usize) {
                // SAFETY: the embedded image stays valid throughout this copying call.
                return unsafe {
                    CreateIconFromResourceEx(data.as_ptr(), len, 1, 0x30000, 32, 32, 0)
                };
            }
        }
    }
    null_mut()
}

#[cfg(test)]
fn run(mut poll: impl FnMut() -> Sample + 'static) -> Result<(), String> {
    run_window(false, |hwnd, _| {
        monitor(hwnd, false, &mut |hwnd| {
            display(hwnd, poll(), false)?;
            Ok(true)
        })
    })
    .map_err(|e| e.to_string())
}

pub type PaintFrame<'a> = dyn FnMut(Sample) -> io::Result<()> + 'a;

/// The caller times a whole frame, including the synchronous paint, and
/// returns false after its final sample. The window handle stays private.
pub fn benchmark(mut tick: impl FnMut(&mut PaintFrame<'_>) -> io::Result<bool>) -> io::Result<()> {
    run_window(true, |hwnd, _| {
        monitor(hwnd, true, &mut |hwnd| {
            // Check each frame outside the timer, including after a display change.
            // SAFETY: this closure runs on the thread that owns the window.
            let mut client = Rect(0, 0, 0, 0);
            unsafe {
                if IsWindowVisible(hwnd) == 0
                || !MonitorFromWindow(hwnd, 0).is_null() // MONITOR_DEFAULTTONULL
                || GetClientRect(hwnd, &mut client) == 0
                || (client.2, client.3) != (WIDTH, HEIGHT)
                {
                    return Err(io::Error::other(
                        "Expected a visible, offscreen 876x480 client",
                    ));
                }
            }
            tick(&mut |sample| display(hwnd, sample, true))
        })
    })
}

fn run_window(
    offscreen: bool,
    body: impl FnOnce(Handle, Handle) -> io::Result<()>,
) -> io::Result<()> {
    const STYLE: u32 = 0x00cf0000; // Full Windows frame with our own nonclient rendering.
    const WS_POPUP: u32 = 0x80000000;
    const WS_EX_TOOLWINDOW: u32 = 0x80;
    const WS_EX_NOACTIVATE: u32 = 0x08000000;
    const SM_XVIRTUALSCREEN: i32 = 76;
    #[cfg(not(test))]
    let name = wide("CoolerSync.Rust.Monitor");
    #[cfg(test)]
    let name = wide(&format!(
        "CoolerSync.Rust.Test.{:?}",
        std::thread::current().id()
    ));
    let title = wide("CoolerSync");
    VIEW.with(|v| *v.borrow_mut() = View::default());
    // SAFETY: class strings and icon stay alive until the class is unregistered.
    // No window or callback is used outside this thread.
    unsafe {
        let class = WindowClass {
            style: 8, // CS_DBLCLKS lets Windows maximize on a header double-click.
            proc: window_proc,
            class_extra: 0,
            window_extra: 0,
            instance: GetModuleHandleW(null()),
            icon: icon(),
            cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
            background: null_mut(),
            menu: null(),
            name: name.as_ptr(),
        };
        let result = if RegisterClassW(&class) == 0 {
            Err(io::Error::last_os_error())
        } else {
            let mut size = Rect(0, 0, WIDTH, HEIGHT);
            let (style, extended, x, y) = if offscreen {
                // Borderless, with the same client size, left of every monitor.
                let left = GetSystemMetrics(SM_XVIRTUALSCREEN) - WIDTH - 32;
                (WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, left, 0)
            } else {
                let area = frame::work_area();
                size.2 = (area.2 - area.0 - 24).clamp(480, 1040);
                size.3 = (area.3 - area.1 - 24).clamp(480, 704);
                (
                    STYLE,
                    0,
                    area.0 + (area.2 - area.0 - size.2) / 2,
                    area.1 + (area.3 - area.1 - size.3) / 2,
                )
            };
            let hwnd = CreateWindowExW(
                extended,
                name.as_ptr(),
                title.as_ptr(),
                style,
                x,
                y,
                size.2 - size.0,
                size.3 - size.1,
                null_mut(),
                null_mut(),
                class.instance,
                null_mut(),
            );
            let result = if hwnd.is_null() {
                Err(io::Error::last_os_error())
            } else {
                // The dark title bar is optional. Load DWM from System32 so
                // a static SDK import library isn't required for the preview.
                if let Some(module) = crate::windows::SystemLibrary::load(c"dwmapi.dll") {
                    if let Some(symbol) = module.symbol(c"DwmSetWindowAttribute") {
                        type SetAttribute =
                            unsafe extern "system" fn(Handle, u32, *const i32, u32) -> i32;
                        let set = std::mem::transmute::<Handle, SetAttribute>(symbol);
                        set(hwnd, 20, &1, 4);
                    }
                }
                let outcome = body(hwnd, class.icon);
                if IsWindow(hwnd) != 0 {
                    DestroyWindow(hwnd);
                }
                outcome
            };
            UnregisterClassW(name.as_ptr(), class.instance);
            result
        };
        if !class.icon.is_null() {
            DestroyIcon(class.icon);
        }
        paint::shutdown();
        result
    }
}

fn display(hwnd: Handle, sample: Sample, synchronous: bool) -> io::Result<()> {
    VIEW.with(|v| {
        let mut v = v.borrow_mut();
        v.values = sample.0;
        v.live = true;
        v.watts = sample.0[7].map(f64::from);
        v.fan_rpm[0] = sample.0[6];
        v.history.retain_mut(|(age, _)| {
            *age += 1.0;
            *age <= 60.0
        });
        v.history.push((0., sample.0));
    });
    // SAFETY: the message loop calls us on the thread that owns this window.
    // Release the sample borrow before UpdateWindow enters window_proc.
    unsafe {
        if !synchronous {
            if IsWindowVisible(hwnd) != 0 {
                InvalidateRect(hwnd, null(), 0);
            }
            return Ok(());
        }
        COPIED.set(false);
        if InvalidateRect(hwnd, null(), 0) == 0 || UpdateWindow(hwnd) == 0 {
            return Err(io::Error::other("Failed to update the benchmark window"));
        }
        if GdiFlush() == 0 || !COPIED.get() {
            return Err(io::Error::other("The benchmark frame was not copied"));
        }
    }
    Ok(())
}

fn monitor(
    hwnd: Handle,
    offscreen: bool,
    tick: &mut impl FnMut(Handle) -> io::Result<bool>,
) -> io::Result<()> {
    const SW_SHOWNOACTIVATE: i32 = 4;
    // SAFETY: run_window owns this window and message storage is valid for every call.
    unsafe {
        if offscreen {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            // STARTUPINFO can override the first ShowWindow with SW_HIDE.
            if IsWindowVisible(hwnd) == 0 {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
        if !tick(hwnd)? {
            return Ok(());
        }
        if SetTimer(hwnd, TIMER, 1000, null()) == 0 {
            return Err(io::Error::last_os_error());
        }
        if !offscreen && !cfg!(test) {
            ShowWindow(hwnd, 5);
        }
        let mut message: Message = std::mem::zeroed();
        loop {
            match GetMessageW(&mut message, null_mut(), 0, 0) {
                -1 => return Err(io::Error::last_os_error()),
                0 if offscreen => return Err(io::Error::other("Benchmark interrupted")),
                0 => return Ok(()),
                _ => {}
            }
            if message.window == hwnd && message.id == WM_TIMER && message.wparam == TIMER {
                if !tick(hwnd)? {
                    return Ok(());
                }
            } else {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

#[test]
fn hidden_window_polls_and_closes() {
    let mut first = true;
    run(move || {
        if !first {
            // SAFETY: the test owns this thread and its message loop.
            unsafe { PostQuitMessage(0) };
        }
        first = false;
        ([None; 8], [false; 8])
    })
    .unwrap();
}

unsafe extern "system" fn window_proc(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize {
    // SAFETY: called by Windows on the owning UI thread. Only Win32-defined
    // system messages below carry pointers, never our application commands.
    unsafe {
        if let Some(result) = popup::message(msg, w, l).or_else(|| frame::message(hwnd, msg, w, l))
        {
            return result;
        }
        if application::route(hwnd, msg, w, l) {
            return 0;
        }
        match msg {
            0x0002 => {
                // WM_DESTROY
                KillTimer(hwnd, TIMER);
                PostQuitMessage(0);
                0
            }
            0x000f => {
                // WM_PAINT
                let mut paint: Paint = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                if !dc.is_null() {
                    let (width, height) = dimensions(hwnd);
                    render(dc, width, height);
                }
                EndPaint(hwnd, &paint);
                0
            }
            0x0014 => 1, // WM_ERASEBKGND: a full frame is copied in one pass.
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

fn render(dc: Handle, width: i32, height: i32) {
    if width < 1 || height < 1 {
        return;
    }
    // SAFETY: all handles are scoped to BeginPaint/EndPaint. Restore the original
    // bitmap before releasing ours. Stock brush and pen are owned by Windows.
    unsafe {
        let buffer = CreateCompatibleDC(dc);
        if buffer.is_null() {
            return;
        }
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        if !bitmap.is_null() {
            let old = SelectObject(buffer, bitmap);
            if !old.is_null() {
                VIEW.with(|v| paint::draw(buffer, width, height, &v.borrow()));
                COPIED.set(BitBlt(dc, 0, 0, width, height, buffer, 0, 0, 0x00cc0020) != 0);
                SelectObject(buffer, old);
            }
            DeleteObject(bitmap);
        }
        DeleteDC(buffer);
    }
}

// Windows SDK declarations for this x64-only binary.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, Eq, PartialEq)]
struct Rect(i32, i32, i32, i32);
#[repr(C)]
struct WindowClass {
    style: u32,
    proc: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
    class_extra: i32,
    window_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: *const u16,
    name: *const u16,
}
#[repr(C)]
struct Message {
    window: Handle,
    id: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    point: [i32; 2],
    private: u32,
}
#[repr(C)]
struct Paint {
    dc: Handle,
    erase: i32,
    area: Rect,
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const WindowClass) -> u16;
    fn UnregisterClassW(name: *const u16, instance: Handle) -> i32;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn CreateIconFromResourceEx(
        data: *const u8,
        size: u32,
        icon: i32,
        version: u32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> Handle;
    fn DestroyIcon(icon: Handle) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn MonitorFromWindow(w: Handle, flags: u32) -> Handle;
    fn GetClientRect(w: Handle, client: *mut Rect) -> i32;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        owner: Handle,
        menu: Handle,
        instance: Handle,
        data: Handle,
    ) -> Handle;
    fn DefWindowProcW(w: Handle, id: u32, wp: usize, lp: isize) -> isize;
    fn ShowWindow(w: Handle, cmd: i32) -> i32;
    fn DestroyWindow(w: Handle) -> i32;
    fn IsWindow(w: Handle) -> i32;
    fn IsWindowVisible(w: Handle) -> i32;
    fn SetTimer(w: Handle, id: usize, ms: u32, callback: *const c_void) -> usize;
    fn KillTimer(w: Handle, id: usize) -> i32;
    fn GetMessageW(msg: *mut Message, hwnd: Handle, first: u32, last: u32) -> i32;
    fn TranslateMessage(msg: *const Message) -> i32;
    fn DispatchMessageW(msg: *const Message) -> isize;
    fn PostQuitMessage(code: i32);
    fn InvalidateRect(w: Handle, area: *const Rect, erase: i32) -> i32;
    fn UpdateWindow(w: Handle) -> i32;
    fn BeginPaint(w: Handle, paint: *mut Paint) -> Handle;
    fn EndPaint(w: Handle, paint: *const Paint) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn GdiFlush() -> i32;
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateCompatibleBitmap(dc: Handle, width: i32, height: i32) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
    fn BitBlt(
        dc: Handle,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        source: Handle,
        sx: i32,
        sy: i32,
        op: u32,
    ) -> i32;
}
