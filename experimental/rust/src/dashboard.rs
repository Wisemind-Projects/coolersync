// SPDX-License-Identifier: MPL-2.0
//! Win32 monitor. Polling happens in the message loop, never inside
//! a foreign callback. Only the eight display values are retained for charts.
mod application;
mod tray;
pub use application::{launch, measure_tray, TrayFrame};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};

type Sample = ([Option<u32>; 8], [bool; 8]);
type Handle = *mut c_void;
const WIDTH: i32 = 876;
const HEIGHT: i32 = 450;
const HISTORY: usize = 60;
const TIMER: usize = 1;
const WM_TIMER: u32 = 0x113;

// No boxed callback or Rust reference crosses the Win32 ABI. Each thread
// owns its monitor, and painting only reads the last completed sample.
thread_local! {
    static SAMPLES: RefCell<[Sample; HISTORY]> =
        const { RefCell::new([([None; 8], [false; 8]); HISTORY]) };
    static COPIED: Cell<bool> = const { Cell::new(false) };
}

const LABELS: [&str; 8] = [
    "CPU temperature",
    "GPU temperature",
    "CPU usage",
    "Memory usage",
    "Motherboard",
    "GPU usage",
    "Fan speed",
    "CPU power",
];
const UNITS: [&str; 8] = ["°C", "°C", "%", "%", "°C", "%", "RPM", "W"];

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
                        "Expected a visible, offscreen 876x450 client",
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
    const STYLE: u32 = 0x00ca0000; // Caption, system menu and minimize button.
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
    let title = wide("CoolerSync — Rust preview");
    // SAFETY: class strings and icon stay alive until the class is unregistered.
    // No window or callback is used outside this thread.
    unsafe {
        let class = WindowClass {
            style: 0,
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
            let (style, extended, x) = if offscreen {
                // Borderless, with the same client size, left of every monitor.
                let left = GetSystemMetrics(SM_XVIRTUALSCREEN) - WIDTH - 32;
                (WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, left)
            } else {
                AdjustWindowRect(&mut size, STYLE, 0);
                (STYLE, 0, i32::MIN)
            };
            let hwnd = CreateWindowExW(
                extended,
                name.as_ptr(),
                title.as_ptr(),
                style,
                x,
                0,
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
        result
    }
}

fn display(hwnd: Handle, sample: Sample, synchronous: bool) -> io::Result<()> {
    SAMPLES.with(|samples| {
        let mut data = samples.borrow_mut();
        data.rotate_left(1);
        data[HISTORY - 1] = sample;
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
    SAMPLES.with(|samples| samples.borrow_mut().fill(([None; 8], [false; 8])));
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
    // SAFETY: Windows supplies the parameters; the callback never dereferences lParam.
    unsafe {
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
                    render(dc, GetClassLongPtrW(hwnd, -14) as Handle);
                }
                EndPaint(hwnd, &paint);
                0
            }
            0x0014 => 1, // WM_ERASEBKGND: a full frame is copied in one pass.
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

// GDI uses BGR values. Keep the palette in the same RGB notation as Art.cs.
const fn rgb(n: u32) -> u32 {
    n.swap_bytes() >> 8
}
const WHITE: u32 = rgb(0xf2f4f6);
const MUTED: u32 = rgb(0xaab2bd);
const CYAN: u32 = rgb(0x52ceff);
const LILAC: u32 = rgb(0xc4a8ff);
const LINE: u32 = rgb(0x343940);

struct Font(Handle);
impl Font {
    fn new(px: i32, weight: i32) -> Self {
        let name = wide("Segoe UI");
        // SAFETY: the font name is null-terminated, and the handle is owned below.
        Self(unsafe { CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, name.as_ptr()) })
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: text() restores the original font before returning.
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}

struct Canvas(Handle);
impl Canvas {
    fn fill(&self, rect: Rect, color: u32) {
        // SAFETY: the memory DC has a stock DC_BRUSH, borrowed for this drawing pass.
        unsafe {
            SetDCBrushColor(self.0, color);
            FillRect(self.0, &rect, GetStockObject(18));
        }
    }

    fn text(&self, x: i32, y: i32, font: &Font, color: u32, s: &str) {
        let text: Vec<_> = s.encode_utf16().collect();
        // SAFETY: the slice length is in UTF-16 units. Never delete a selected font.
        unsafe {
            let prior = SelectObject(self.0, font.0);
            SetTextColor(self.0, color);
            TextOutW(self.0, x, y, text.as_ptr(), text.len() as i32);
            SelectObject(self.0, prior);
        }
    }

    fn draw(&self, logo: Handle, history: &[Sample; HISTORY]) {
        let label = Font::new(16, 500);
        let small = Font::new(14, 400);
        let title = Font::new(25, 700);
        let value = Font::new(36, 600);
        let (readings, shared) = history[HISTORY - 1];
        let count = readings.iter().flatten().count();
        self.fill(Rect(0, 0, WIDTH, HEIGHT), rgb(0x101113));
        if !logo.is_null() {
            // SAFETY: this is a borrowed icon belonging to the registered class.
            unsafe {
                DrawIconEx(self.0, 19, 18, logo, 32, 32, 0, null_mut(), 3);
            }
        }
        self.text(59, 16, &title, WHITE, "CoolerSync");
        self.fill(Rect(205, 24, 206, 45), LINE);
        self.text(222, 24, &small, CYAN, "RUST PREVIEW");
        self.text(744, 23, &label, WHITE, &format!("{count}/8 readings"));

        for (position, i) in [0, 2, 7, 6, 1, 5, 3, 4].into_iter().enumerate() {
            let x = 20 + (position as i32 % 4) * 212;
            let y = 68 + (position as i32 / 4) * 172;
            // SAFETY: all paths draw into the temporary memory DC.
            unsafe {
                SetDCBrushColor(self.0, rgb(0x1b1d20));
                SetDCPenColor(self.0, LINE);
                RoundRect(self.0, x, y, x + 200, y + 160, 20, 20);
            }
            let (origin, color) = match (readings[i], shared[i]) {
                (None, _) => ("Unavailable", MUTED),
                (_, true) => ("Shared", LILAC),
                _ => ("Native", CYAN),
            };
            self.text(x + 16, y + 13, &label, MUTED, LABELS[i]);
            let number = readings[i].map_or_else(|| "—".to_owned(), |n| n.to_string());
            self.text(x + 15, y + 36, &value, WHITE, &number);
            if readings[i].is_some() {
                // Segoe UI uses tabular numerals. Keep even a five-digit RPM in its tile.
                self.text(
                    x + 21 + 21 * number.len() as i32,
                    y + 56,
                    &label,
                    MUTED,
                    UNITS[i],
                );
            }
            self.fill(Rect(x + 16, y + 120, x + 184, y + 121), LINE);

            // One column per sample. Missing values leave gaps, not fabricated zeros.
            let peak = history
                .iter()
                .filter_map(|s| s.0[i])
                .max()
                .unwrap_or(1)
                .max(1);
            let scale = if matches!(i, 2 | 3 | 5) { 100 } else { peak };
            for (k, sample) in history.iter().enumerate() {
                if let Some(v) = sample.0[i] {
                    let height = (f64::from(v) / f64::from(scale)).min(1.0) * 30.0;
                    let left = x + 16 + (k * 168 / HISTORY) as i32;
                    let ink = if sample.1[i] { LILAC } else { CYAN };
                    self.fill(Rect(left, y + 119 - height as i32, left + 2, y + 120), ink);
                }
            }
            self.fill(Rect(x + 16, y + 136, x + 22, y + 142), color);
            self.text(x + 30, y + 129, &small, color, origin);
        }
        application::footer(self, &small);
    }
}

fn render(dc: Handle, logo: Handle) {
    // SAFETY: all handles are scoped to BeginPaint/EndPaint. Restore the original
    // bitmap before releasing ours. Stock brush and pen are owned by Windows.
    unsafe {
        let buffer = CreateCompatibleDC(dc);
        if buffer.is_null() {
            return;
        }
        let bitmap = CreateCompatibleBitmap(dc, WIDTH, HEIGHT);
        if !bitmap.is_null() {
            let old = SelectObject(buffer, bitmap);
            if !old.is_null() {
                SelectObject(buffer, GetStockObject(18)); // DC_BRUSH
                SelectObject(buffer, GetStockObject(19)); // DC_PEN
                SetBkMode(buffer, 1); // TRANSPARENT
                SAMPLES.with(|samples| Canvas(buffer).draw(logo, &samples.borrow()));
                COPIED.set(BitBlt(dc, 0, 0, WIDTH, HEIGHT, buffer, 0, 0, 0x00cc0020) != 0);
                SelectObject(buffer, old);
            }
            DeleteObject(bitmap);
        }
        DeleteDC(buffer);
    }
}

// Windows SDK declarations for this x64-only binary.
#[repr(C)]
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
    fn GetClassLongPtrW(w: Handle, field: i32) -> usize;
    fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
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
    fn FillRect(dc: Handle, area: *const Rect, brush: Handle) -> i32;
    fn DrawIconEx(
        dc: Handle,
        x: i32,
        y: i32,
        icon: Handle,
        width: i32,
        height: i32,
        step: u32,
        brush: Handle,
        flags: u32,
    ) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn GdiFlush() -> i32;
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateCompatibleBitmap(dc: Handle, width: i32, height: i32) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
    fn GetStockObject(id: i32) -> Handle;
    fn SetDCBrushColor(dc: Handle, color: u32) -> u32;
    fn SetDCPenColor(dc: Handle, color: u32) -> u32;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn RoundRect(dc: Handle, x: i32, y: i32, right: i32, bottom: i32, rx: i32, ry: i32) -> i32;
    fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        angle: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        precision: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        name: *const u16,
    ) -> Handle;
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
