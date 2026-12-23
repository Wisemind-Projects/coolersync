// SPDX-License-Identifier: MPL-2.0
//! The live and measured applications use the same hidden window, timer,
//! sensor path, tray icon and sender. The benchmark has no interactive commands.
use super::{
    tray::{Action, Tray},
    *,
};
use crate::{hid, packet, Monitor, NativeSample};
use std::{
    env,
    ffi::OsString,
    time::{Duration, Instant},
};

const COMMAND: u32 = 0x8000 + 213;
const OPEN: usize = 1;
const MENU: usize = 2;
const TOGGLE: usize = 3;
const RECREATE: usize = 4;
const BUTTON: Rect = Rect(678, 407, 856, 441);

#[derive(Clone, Copy, Default)]
struct View {
    enabled: bool,
    ready: bool,
    label: &'static str,
    sent: u64,
}

thread_local! {
    // Only copies enter the reentrant window procedure. The loop owns the
    // actual session and never calls the driver from a window callback.
    static VIEW: Cell<Option<View>> = const { Cell::new(None) };
    static TASKBAR: Cell<u32> = const { Cell::new(0) };
    static MEASURING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn footer(canvas: &Canvas, font: &Font) {
    let Some(view) = VIEW.get() else {
        canvas.text(20, 415, font, MUTED, "Last 60 samples   ·   Monitor only");
        return;
    };
    let state = if view.sent > 0 {
        format!("{}   ·   {} sent", view.label, view.sent)
    } else {
        view.label.to_owned()
    };
    canvas.text(20, 415, font, MUTED, &state);
    let (ink, caption) = if view.enabled {
        (LILAC, "Stop sending")
    } else if view.ready {
        (CYAN, "Start sending")
    } else {
        (MUTED, "USB unavailable")
    };
    canvas.fill(BUTTON, rgb(0x232930));
    canvas.text(696, 415, font, ink, caption);
}

fn inside_button(l: isize) -> bool {
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    (BUTTON.0..BUTTON.2).contains(&x) && (BUTTON.1..BUTTON.3).contains(&y)
}

pub(super) fn route(hwnd: Handle, msg: u32, w: usize, l: isize) -> bool {
    if VIEW.get().is_none() {
        return false;
    }
    let command = match msg {
        0x0010 => {
            // WM_CLOSE
            // SAFETY: this window owns a live notification icon.
            unsafe {
                ShowWindow(hwnd, 0);
            }
            return true;
        }
        0x0112 if w & 0xfff0 == 0xf020 => {
            // SC_MINIMIZE
            unsafe {
                ShowWindow(hwnd, 0);
            }
            return true;
        }
        id if id != 0 && id == TASKBAR.get() => RECREATE,
        _ if MEASURING.get() => return false,
        tray::CALLBACK if w == 1 => match l {
            0x0202 => OPEN, // left up
            0x0205 => MENU, // right up
            _ => return true,
        },
        0x007b => MENU,
        0x0202 if inside_button(l) => TOGGLE,
        _ => return false,
    };
    // SAFETY: these are scalar commands only, processed after any nested shell messages.
    unsafe {
        PostMessageW(hwnd, COMMAND, command, 0);
    }
    true
}

#[derive(Default)]
struct Output {
    view: View,
    consecutive: u8,
    session: Option<hid::Session>,
}

impl Output {
    fn stop(&mut self, label: &'static str) {
        self.session = None;
        self.view.enabled = false;
        self.view.label = label;
        self.consecutive = 0;
    }
    fn toggle(&mut self) {
        if self.view.enabled {
            self.stop("USB off");
        } else if self.view.ready {
            self.view.enabled = true;
            self.view.label = "Checking readings…";
            self.view.sent = 0;
        }
    }
    fn update(&mut self, sample: &NativeSample) -> Result<bool, &'static str> {
        self.view.ready = !sample.shared.contains(&true)
            && packet(sample.values).is_some()
            && sample.started.elapsed() <= Duration::from_secs(5);
        if !self.view.enabled {
            if matches!(
                self.view.label,
                "" | "USB off" | "USB needs eight native readings"
            ) {
                self.view.label = if self.view.ready {
                    "USB off"
                } else {
                    "USB needs eight native readings"
                };
            }
            return Ok(false);
        }
        if !self.view.ready {
            self.consecutive = 0;
            if self.session.is_some() {
                return Err("USB stopped · missing or stale native reading");
            }
            self.view.label = "Waiting for eight native readings";
            return Ok(false);
        }
        self.consecutive = self.consecutive.saturating_add(1);
        if self.consecutive < 3 {
            self.view.label = "Checking readings…";
            return Ok(false);
        }
        if self.session.is_none() {
            self.session = Some(hid::Session::begin(self.view.enabled)?);
        }
        if let Some(session) = &mut self.session {
            session.send(sample)?;
            self.view.sent += 1;
            self.view.label = "USB active";
            return Ok(true);
        }
        Ok(false)
    }
}

#[derive(Default)]
struct Options {
    hidden: bool,
    send: bool,
    source: Vec<OsString>,
}

fn options(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut result = Options::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--tray") if !result.hidden => result.hidden = true,
            Some("--send") if !result.send => result.send = true,
            Some("--native") if result.source.is_empty() => result.source.push(arg),
            Some("--status") if result.source.is_empty() => {
                let path = args
                    .next()
                    .filter(|s| !s.is_empty() && !s.to_string_lossy().starts_with("--"))
                    .ok_or("Expected a status file path")?;
                result.source.extend([arg, path]);
            }
            _ => return Err("Use [--tray] [--send] [--native | --status PATH]".into()),
        }
    }
    if result.send {
        if result.source.len() > 1 {
            return Err("USB output requires native readings".into());
        }
        result.source = vec!["--native".into()];
    }
    Ok(result)
}

pub fn launch() -> Result<(), String> {
    let args = options(env::args_os().skip(1))?;
    let monitor = Monitor::from_options(args.source.into_iter())?;
    run(monitor, args.hidden, args.send, None).map_err(|e| e.to_string())
}

pub struct TrayFrame {
    pub elapsed: Duration,
    pub coverage: usize,
    pub packet: bool,
    pub sent: bool,
    pub hidden: bool,
}

type Observer<'a> = dyn FnMut(TrayFrame) -> io::Result<bool> + 'a;

pub fn measure_tray(
    send: bool,
    mut observer: impl FnMut(TrayFrame) -> io::Result<bool>,
) -> io::Result<()> {
    run(Monitor::native(), true, send, Some(&mut observer))
}

fn run(
    mut monitor: Monitor,
    hidden: bool,
    send: bool,
    mut observer: Option<&mut Observer<'_>>,
) -> io::Result<()> {
    run_window(false, |hwnd, icon| {
        let measuring = observer.is_some();
        let mut tray = Tray::new(hwnd, icon, measuring)?;
        let mut output = Output::default();
        output.view.enabled = send;
        TASKBAR.set(tray.taskbar_created());
        MEASURING.set(measuring);
        VIEW.set(Some(output.view));
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                VIEW.set(None);
                MEASURING.set(false);
                TASKBAR.set(0);
            }
        }
        let _reset = Reset;
        SAMPLES.with(|s| s.borrow_mut().fill(([None; 8], [false; 8])));
        // SAFETY: the window and its timer belong to this thread until run_window returns.
        unsafe {
            ShowWindow(hwnd, if hidden { 0 } else { 5 });
            if hidden {
                ShowWindow(hwnd, 0);
            }
            if SetTimer(hwnd, TIMER, 1000, null()) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        let mut message: Message = unsafe { std::mem::zeroed() };
        loop {
            let started = Instant::now();
            let (values, shared) = monitor.poll();
            let sample = NativeSample {
                started,
                values,
                shared,
            };
            let sent = match output.update(&sample) {
                Ok(ok) => ok,
                Err(error) => {
                    output.stop(error);
                    if measuring {
                        return Err(io::Error::other(error));
                    }
                    false
                }
            };
            VIEW.set(Some(output.view));
            display(hwnd, (values, shared), false)?;
            let cpu = values[0].map_or_else(|| "—".into(), |n| format!("{n} °C"));
            let shell = tray.update(&format!(
                "CoolerSync Rust  ·  CPU {cpu}  ·  {}",
                output.view.label
            ));
            // Explorer may be restarting. The next tick retries registration.
            if measuring {
                shell?;
            }
            if let Some(record) = &mut observer {
                let frame = TrayFrame {
                    elapsed: started.elapsed(),
                    coverage: values.iter().flatten().count(),
                    packet: output.view.ready,
                    sent,
                    hidden: unsafe { IsWindowVisible(hwnd) == 0 },
                };
                if !record(frame)? {
                    return Ok(());
                }
            }

            // SAFETY: the message loop owns the HWND and dispatches Windows messages
            // on its creating thread. All UI commands run outside the window procedure.
            loop {
                match unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } {
                    -1 => return Err(io::Error::last_os_error()),
                    0 if measuring => return Err(io::Error::other("Tray measurement interrupted")),
                    0 => return Ok(()),
                    _ => {}
                }
                if message.window == hwnd && message.id == WM_TIMER && message.wparam == TIMER {
                    break;
                }
                if message.window == hwnd && message.id == COMMAND {
                    if message.wparam == RECREATE {
                        let shell = tray.recreate();
                        if measuring {
                            shell?;
                        }
                        continue;
                    }
                    if measuring {
                        continue;
                    }
                    let action = match message.wparam {
                        OPEN => Some(Action::Open),
                        MENU => tray.menu(output.view.enabled, output.view.ready),
                        TOGGLE => Some(Action::Toggle),
                        _ => None,
                    };
                    match action {
                        Some(Action::Exit) => return Ok(()),
                        Some(Action::Open) => unsafe {
                            ShowWindow(hwnd, 9);
                            SetForegroundWindow(hwnd);
                            InvalidateRect(hwnd, null(), 0);
                        },
                        Some(Action::Toggle) => {
                            output.toggle();
                            VIEW.set(Some(output.view));
                            let _ =
                                tray.update(&format!("CoolerSync Rust  ·  {}", output.view.label));
                            unsafe {
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                        None => {}
                    }
                } else {
                    unsafe {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
            }
        }
    })
}

#[link(name = "user32")]
extern "system" {
    fn PostMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> i32;
    fn SetForegroundWindow(hwnd: Handle) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[link(name = "user32")]
    extern "system" {
        fn SendMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
        fn PeekMessageW(msg: *mut Message, hwnd: Handle, first: u32, last: u32, flags: u32) -> i32;
    }

    #[test]
    fn tray_callbacks_and_caption_controls_use_the_live_window() {
        run_window(true, |hwnd, _| {
            VIEW.set(Some(View::default()));
            // SAFETY: all messages target our own offscreen test window. The
            // test inspects commands without opening a menu or a USB session.
            unsafe {
                let mut msg: Message = std::mem::zeroed();
                for (id, w) in [(0x0112, 0xf020), (0x0010, 0)] {
                    ShowWindow(hwnd, 4);
                    ShowWindow(hwnd, 4);
                    assert_ne!(IsWindowVisible(hwnd), 0);
                    SendMessageW(hwnd, id, w, 0);
                    assert_ne!(IsWindow(hwnd), 0);
                    assert_eq!(IsWindowVisible(hwnd), 0);
                }
                for (mouse, action) in [(0x0202, OPEN), (0x0205, MENU)] {
                    SendMessageW(hwnd, tray::CALLBACK, 1, mouse);
                    assert_ne!(PeekMessageW(&mut msg, hwnd, COMMAND, COMMAND, 1), 0);
                    assert_eq!(msg.wparam, action);
                }
                SendMessageW(hwnd, tray::CALLBACK, 99, 0x0202);
                assert_eq!(PeekMessageW(&mut msg, hwnd, COMMAND, COMMAND, 1), 0);
                MEASURING.set(true);
                SendMessageW(hwnd, tray::CALLBACK, 1, 0x0205);
                SendMessageW(hwnd, 0x0202, 0, (420 << 16) | 740);
                assert_eq!(PeekMessageW(&mut msg, hwnd, COMMAND, COMMAND, 1), 0);
                MEASURING.set(false);
            }
            VIEW.set(None);
            Ok(())
        })
        .unwrap();
    }
    fn args(list: &[&str]) -> Result<Options, String> {
        options(list.iter().map(OsString::from))
    }
    #[test]
    fn only_explicit_send_can_enable_output_at_launch() {
        assert!(!args(&["--tray"]).unwrap().send);
        let o = args(&["--send", "--tray"]).unwrap();
        assert!(o.send && o.hidden);
        assert_eq!(o.source, ["--native"]);
        for a in [
            &["--send", "--send"][..],
            &["--send", "--status", "file"],
            &["--status", "--send"],
            &["--native", "--test"],
        ] {
            assert!(args(a).is_err());
        }
    }
    #[test]
    fn imported_or_expired_samples_never_arm_output() {
        let mut o = Output::default();
        let mut s = NativeSample {
            started: Instant::now(),
            values: [Some(1); 8],
            shared: [false; 8],
        };
        assert_eq!(o.update(&s), Ok(false));
        o.toggle();
        assert_eq!(o.update(&s), Ok(false));
        assert_eq!(o.update(&s), Ok(false));
        s.shared[4] = true;
        assert_eq!(o.update(&s), Ok(false));
        assert_eq!(o.consecutive, 0);
        s.shared[4] = false;
        s.started -= Duration::from_secs(6);
        assert_eq!(o.update(&s), Ok(false));
        assert!(!o.view.ready);
        o.toggle();
        assert!(!o.view.enabled);
        assert!(o.session.is_none());
    }
}
