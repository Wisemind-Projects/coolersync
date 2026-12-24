// SPDX-License-Identifier: MPL-2.0
//! Window messages only carry scalar commands. Host polling, USB and the
//! freshness guard run independently of modal dialogs and UI painting.
use super::{
    dialogs::Instance,
    frame::Input,
    polling::{Mode, Snapshot},
    tray::{Action, Tray},
    worker::{State, Worker},
    *,
};
use crate::{
    i18n::tr,
    sensors::{Choice, Preferences},
};
use std::{
    env,
    ffi::OsString,
    path::PathBuf,
    time::{Duration, Instant},
};

const COMMAND: u32 = 0x8000 + 213;
const OPEN: usize = 1;
const MENU: usize = 2;
const HIDE: usize = 3;
const RECREATE: usize = 4;
const GUIDANCE: usize = 5;

thread_local! {
 static TASKBAR:Cell<u32>=const{Cell::new(0)};
 static MEASURING:Cell<bool>=const{Cell::new(false)};
}

pub(super) fn route(hwnd: Handle, msg: u32, w: usize, l: isize) -> bool {
    let taskbar = TASKBAR.get();
    if taskbar == 0 {
        return false;
    }
    let cmd = match msg {
        id if id == taskbar => RECREATE,
        _ if MEASURING.get() => return false,
        0x0010 => HIDE,
        tray::CALLBACK if w == 1 => match l {
            0x0202 => OPEN,
            0x0205 => MENU,
            0x0405 => GUIDANCE,
            _ => return true,
        },
        0x007b => MENU,
        _ => return false,
    };
    // SAFETY: receiver belongs to this thread. No pointers are posted.
    unsafe {
        PostMessageW(hwnd, COMMAND, cmd, 0);
    }
    true
}

#[derive(Default)]
struct Options {
    hidden: bool,
    send: bool,
    system: bool,
    monitor: bool,
    mode: Mode,
}
fn options(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut o = Options::default();
    let mut selected = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--tray") if !o.hidden => o.hidden = true,
            Some("--send") if !o.send => o.send = true,
            Some("--monitor") if !o.monitor => o.monitor = true,
            Some("--system") if !o.system => o.system = true,
            Some(mode @ ("--native" | "--compat" | "--status")) if !selected => {
                selected = true;
                o.mode = match mode {
                    "--native" => Mode::Native,
                    "--status" => Mode::Preview(PathBuf::from(
                        args.next()
                            .filter(|s| !s.is_empty() && !s.to_string_lossy().starts_with("--"))
                            .ok_or("Expected a status file path")?,
                    )),
                    _ => Mode::compatible()?,
                };
            }
            _ => {
                return Err(
                    "Use [--tray] [--send | --monitor] [--system] [--compat | --native | --status PATH]".into(),
                )
            }
        }
    }
    if o.send && o.monitor {
        return Err("Choose either --send or --monitor".into());
    }
    if o.send && matches!(o.mode, Mode::Preview(_)) {
        return Err("Read-only preview".into());
    }
    Ok(o)
}

impl Options {
    fn start_sending(&self, p: &Preferences) -> bool {
        !self.monitor && !matches!(self.mode, Mode::Preview(_)) && p.auto_send.unwrap_or(self.send)
    }
}

pub fn launch() -> Result<(), String> {
    let args = options(env::args_os().skip(1))?;
    let Some(instance) = Instance::acquire(args.hidden).map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let mut p = Preferences::load();
    if args.system {
        p.channel = 1;
    }
    run(args, p, Some(instance), None).map_err(|e| e.to_string())
}

pub struct TrayFrame {
    pub elapsed: Duration,
    pub coverage: usize,
    pub packet: bool,
    pub sent: bool,
    pub hidden: bool,
}
type Observer<'a> = dyn FnMut(TrayFrame) -> io::Result<bool> + 'a;

/// Run the default provider end to end without enabling commands,
/// writing user preferences or acquiring a USB reservation.
pub fn check_default_tray() -> io::Result<()> {
    let mut ticks = 0;
    run(
        Options {
            hidden: true,
            monitor: true,
            ..Default::default()
        },
        Preferences::default(),
        None,
        Some(&mut |frame| {
            if !frame.hidden || frame.sent {
                return Err(io::Error::other("Unexpected tray or USB state"));
            }
            ticks += 1;
            if ticks == 3 {
                println!(
                    "{}",
                    serde_json::json!({"updates":ticks,"hidden":frame.hidden,"coverage":frame.coverage,"packet":frame.packet,"sent":frame.sent})
                );
            }
            Ok(ticks < 3)
        }),
    )
}

pub fn measure_tray(
    send: bool,
    mut observer: impl FnMut(TrayFrame) -> io::Result<bool>,
) -> io::Result<()> {
    run(
        Options {
            hidden: true,
            send,
            mode: Mode::Native,
            ..Default::default()
        },
        Preferences {
            interval: 1000,
            ..Default::default()
        },
        None,
        Some(&mut observer),
    )
}

fn sources_changed(p: &Preferences, n: &Preferences) -> bool {
    p.gpu != n.gpu
        || p.cpu != n.cpu
        || p.board != n.board
        || p.fan != n.fan
        || p.channel != n.channel
}

struct Dashboard {
    hwnd: Handle,
    tray: Tray,
    worker: Worker,
    prefs: Preferences,
    state: State,
    last: Option<Snapshot>,
    history: Vec<(Instant, crate::Values)>,
    hinted: bool,
    notified: bool,
    preview: bool,
    measuring: bool,
}

impl Dashboard {
    fn hidden(&self) -> bool {
        // SAFETY: window lives for the duration of this session.
        unsafe { IsWindowVisible(self.hwnd) == 0 }
    }
    fn key_state(&self) -> (bool, bool) {
        (
            self.state.enabled,
            self.last.as_ref().is_some_and(Snapshot::ready),
        )
    }
    fn refresh(&mut self) -> io::Result<()> {
        let pt = self.prefs.portuguese;
        let current = self.last.as_ref();
        let hidden = self.hidden();
        let text = VIEW.with(|v| {
            let mut v = v.borrow_mut();
            reports::fill(&mut v, &self.prefs, current, &self.state);
            let now = Instant::now();
            self.history
                .retain(|(at, _)| now.duration_since(*at).as_secs_f32() <= 60.);
            v.history = self
                .history
                .iter()
                .map(|(at, n)| (now.duration_since(*at).as_secs_f32(), *n))
                .collect();
            let cpu = v.values[0].map_or(String::new(), |n| format!("  •  CPU {n} °C"));
            let activity = if v.active {
                "Sending"
            } else if v.enabled {
                "Waiting"
            } else {
                "Updates off"
            };
            format!("CoolerSync Rust{cpu}  •  {}", tr(activity, pt))
        });
        let shell = self.tray.update(&text);
        if self.measuring {
            return shell;
        }
        if !self.preview {
            let _ = reports::log(current, &self.prefs, &self.state, hidden, false);
        }
        if hidden && !self.hinted && current.is_some_and(|s| s.sel.pending.is_some()) {
            let note = VIEW.with(|v| v.borrow().note.clone());
            self.tray.balloon(&note, false);
            self.hinted = true;
        }
        repaint(self.hwnd);
        Ok(())
    }

    fn receive(&mut self) -> io::Result<Option<TrayFrame>> {
        let Some(u) = self.worker.take() else {
            return Ok(None);
        };
        if self.measuring && u.snapshot.failure {
            return Err(io::Error::other("The sensor provider is unavailable."));
        }
        if let Some(error) = u.state.error {
            if self.measuring {
                return Err(io::Error::other(error));
            }
            if self.hidden() && self.state.error != Some(error) {
                self.tray.balloon(tr(error, self.prefs.portuguese), true);
            }
        }
        let now = u.snapshot.sample.started;
        let values = u.snapshot.sel.values;
        self.state = u.state;
        if u.snapshot.fresh() {
            if self.history.len() >= 120 {
                self.history.remove(0);
            }
            self.history.push((now, values));
        }
        self.last = Some(u.snapshot);
        self.refresh()?;
        Ok(Some(TrayFrame {
            elapsed: now.elapsed(),
            coverage: values.iter().flatten().count(),
            packet: crate::packet(values).is_some(),
            sent: u.sent,
            hidden: self.hidden(),
        }))
    }

    fn apply(&mut self, p: Preferences) -> io::Result<()> {
        if self.prefs == p {
            return Ok(());
        }
        let reset = sources_changed(&self.prefs, &p);
        if reset {
            self.last = None;
            self.history.clear();
            self.state.active = false;
            self.state.error = None;
            self.hinted = false;
        }
        self.prefs = p;
        self.worker.configure(&self.prefs, reset);
        self.refresh()?;
        if !self.preview && self.prefs.save().is_err() {
            dialogs::alert(
                self.hwnd,
                "Preferences could not be saved.",
                self.prefs.portuguese,
            );
        }
        Ok(())
    }
    fn toggle(&mut self) -> io::Result<()> {
        let (enabled, ready) = self.key_state();
        if self.preview || (!enabled && !ready) {
            return Ok(());
        }
        self.state.enabled = !enabled;
        self.state.error = None;
        self.state.active = false;
        self.worker.sending(!enabled);
        self.refresh()
    }
    fn open(&self) {
        // SAFETY: a hidden window should keep its prior maximized state.
        unsafe {
            ShowWindow(self.hwnd, if IsIconic(self.hwnd) != 0 { 9 } else { 5 });
            SetForegroundWindow(self.hwnd);
        }
        repaint(self.hwnd);
    }
    fn hide(&mut self) -> io::Result<()> {
        unsafe {
            ShowWindow(self.hwnd, 0);
        }
        if !self.notified {
            self.notified = true;
            self.tray.balloon(tr("Monitoring continues in the system tray. Click to open or right-click to exit.",self.prefs.portuguese),false);
        }
        self.refresh()
    }
    fn page(&self, settings: bool, details: bool) {
        VIEW.with(|v| {
            let mut v = v.borrow_mut();
            v.settings = settings;
            v.details = details;
            v.focus = None;
            v.hover = None;
        });
        repaint(self.hwnd);
    }
    fn prompt(&mut self, key: Key) -> io::Result<()> {
        let Some(rect) = frame::bounds(self.hwnd, key) else {
            return Ok(());
        };
        let choices = match key {
            Key::Language => [("English", false), ("Português", true)]
                .into_iter()
                .map(|(name, pt)| Choice {
                    label: name.into(),
                    checked: self.prefs.portuguese == pt,
                    enabled: true,
                    next: Preferences {
                        portuguese: pt,
                        ..self.prefs.clone()
                    },
                })
                .collect(),
            Key::Selector(i) => {
                let empty = crate::sensors::Inventory::default();
                self.prefs
                    .choices(i, self.last.as_ref().map_or(&empty, |s| &s.inv))
            }
            _ => return Ok(()),
        };
        let selected = popup::select(self.hwnd, rect, &choices);
        if let Some(choice) = selected.and_then(|i| choices.get(i)).filter(|c| c.enabled) {
            self.apply(choice.next.clone())?;
        }
        Ok(())
    }
    fn activate(&mut self, key: Key) -> io::Result<()> {
        let (settings, details) = VIEW.with(|v| {
            let v = v.borrow();
            (v.settings, v.details)
        });
        match key {
            Key::Settings => self.page(!settings, false),
            Key::Details => self.page(false, !details),
            Key::Language | Key::Selector(_) => self.prompt(key)?,
            Key::Send => self.toggle()?,
            Key::Hide => self.hide()?,
            Key::Minimize => unsafe {
                ShowWindow(self.hwnd, 6);
            },
            Key::Maximize => unsafe {
                ShowWindow(
                    self.hwnd,
                    if frame::IsZoomed(self.hwnd) != 0 {
                        9
                    } else {
                        3
                    },
                );
            },
            Key::Resolve => {
                if let Some(i) = self.last.as_ref().and_then(|s| s.sel.pending) {
                    self.page(true, false);
                    frame::focus(self.hwnd, Some(Key::Selector(i)));
                    self.prompt(Key::Selector(i))?;
                }
            }
            Key::Fan(channel) => {
                if self
                    .last
                    .as_ref()
                    .is_some_and(|s| s.sel.fan_rpm.get(channel).is_some_and(Option::is_some))
                {
                    self.apply(Preferences {
                        channel,
                        ..self.prefs.clone()
                    })?;
                }
            }
            Key::Startup => dialogs::startup(self.hwnd, self.prefs.portuguese),
            Key::Export => {
                if let Some(s) = self.last.as_ref().filter(|s| s.fresh()) {
                    dialogs::export(
                        self.hwnd,
                        &reports::report(s, &self.state),
                        self.prefs.portuguese,
                    );
                }
            }
        }
        Ok(())
    }

    fn command(&mut self, cmd: usize) -> io::Result<bool> {
        if cmd == RECREATE {
            let _ = self.tray.recreate();
            return Ok(true);
        }
        if self.measuring {
            return Ok(true);
        }
        match cmd {
            HIDE => self.hide()?,
            GUIDANCE => {
                self.open();
                self.activate(Key::Resolve)?;
            }
            OPEN => self.open(),
            MENU => {
                let (enabled, ready) = self.key_state();
                match self.tray.menu(enabled, ready, self.prefs.portuguese) {
                    Some(Action::Exit) => return Ok(false),
                    Some(Action::Open) => self.open(),
                    Some(Action::Toggle) => self.toggle()?,
                    None => (),
                }
            }
            _ => (),
        }
        Ok(true)
    }
}

fn run(
    args: Options,
    prefs: Preferences,
    instance: Option<Instance>,
    mut observer: Option<&mut Observer<'_>>,
) -> io::Result<()> {
    run_window(false, |hwnd, icon| {
        let measuring = observer.is_some();
        let tray = Tray::new(hwnd, icon, measuring)?;
        let enabled = args.start_sending(&prefs);
        let preview = matches!(args.mode, Mode::Preview(_));
        let worker = Worker::start(hwnd, args.mode, prefs.clone(), enabled)?;
        TASKBAR.set(tray.taskbar_created());
        MEASURING.set(measuring);
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                TASKBAR.set(0);
                MEASURING.set(false);
            }
        }
        let _reset = Reset;
        let mut tips = tips::Tips::default();
        let mut ui = Dashboard {
            hwnd,
            tray,
            worker,
            prefs,
            state: State {
                enabled,
                ..Default::default()
            },
            last: None,
            history: Vec::new(),
            hinted: false,
            notified: false,
            preview,
            measuring,
        };
        // SAFETY: the UI thread owns this window and its timer until run_window returns.
        unsafe {
            ShowWindow(hwnd, if args.hidden { 0 } else { 5 });
            if args.hidden {
                ShowWindow(hwnd, 0);
            }
            if SetTimer(hwnd, TIMER, 400, null()) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        ui.refresh()?;
        let mut msg: Message = unsafe { std::mem::zeroed() };
        loop {
            match unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } {
                -1 => return Err(io::Error::last_os_error()),
                0 if measuring => return Err(io::Error::other("Tray measurement interrupted")),
                0 => break,
                _ => (),
            }
            if msg.window == hwnd {
                if msg.id == worker::RESULT || (msg.id == WM_TIMER && msg.wparam == TIMER) {
                    if instance.as_ref().is_some_and(Instance::reveal_requested) {
                        ui.open();
                    }
                    // Shell menus and file dialogs run a nested message pump. The
                    // watchdog also drains a wake-up delivered during that pump.
                    if let Some(frame) = ui.receive()? {
                        if let Some(observe) = &mut observer {
                            if !observe(frame)? {
                                break;
                            }
                        }
                    } else if ui.last.as_ref().is_some_and(|s| !s.fresh())
                        && VIEW.with(|v| v.borrow().live)
                    {
                        ui.refresh()?;
                    }
                    continue;
                }
                if msg.id == COMMAND {
                    if !ui.command(msg.wparam)? {
                        break;
                    }
                    continue;
                }
                if !measuring {
                    tips.relay(&msg);
                    if let Some(input) = frame::input(&msg) {
                        match input {
                            Input::Back => ui.page(false, false),
                            Input::Activate(key) => ui.activate(key)?,
                        }
                        continue;
                    }
                }
            }
            // SAFETY: DispatchMessageW only receives messages delivered to this thread.
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        drop(ui.worker);
        if !measuring && !preview {
            let _ = reports::log(None, &ui.prefs, &ui.state, false, true);
        }
        Ok(())
    })
}

#[link(name = "user32")]
extern "system" {
    fn PostMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> i32;
    fn SetForegroundWindow(hwnd: Handle) -> i32;
    fn IsIconic(hwnd: Handle) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(list: &[&str]) -> Result<Options, String> {
        options(list.iter().map(OsString::from))
    }
    #[test]
    fn explicit_consent_or_saved_launch_choice_and_preview_is_read_only() {
        let defaults = Preferences::default();
        assert!(!args(&["--tray"]).unwrap().start_sending(&defaults));
        let o = args(&["--tray", "--send", "--system", "--native"]).unwrap();
        assert!(o.hidden && o.system && o.mode == Mode::Native && o.start_sending(&defaults));
        let disabled = Preferences {
            auto_send: Some(false),
            ..Default::default()
        };
        assert!(!o.start_sending(&disabled));
        let enabled = Preferences {
            auto_send: Some(true),
            ..Default::default()
        };
        assert!(args(&[]).unwrap().start_sending(&enabled));
        assert!(!args(&["--monitor"]).unwrap().start_sending(&enabled));
        assert!(args(&["--monitor", "--send"]).is_err());
        assert!(!args(&["--status", "file"]).unwrap().start_sending(&enabled));
        for a in [
            &["--send", "--send"][..],
            &["--send", "--status", "file"],
            &["--status", "--send"],
            &["--native", "--compat"],
            &["--send", "--bad"],
        ] {
            assert!(args(a).is_err());
        }
    }
    #[test]
    fn standalone_cannot_opt_into_the_managed_provider() {
        assert_eq!(
            args(&[]).unwrap().mode == Mode::Native,
            cfg!(feature = "standalone")
        );
        assert_eq!(args(&["--compat"]).is_err(), cfg!(feature = "standalone"));
    }
    #[test]
    fn changing_sources_invalidates_samples_but_language_does_not() {
        let default = Preferences::default();
        let mut changed = Preferences {
            portuguese: true,
            interval: 3000,
            ..Default::default()
        };
        assert!(!sources_changed(&default, &changed));
        changed.channel = 1;
        assert!(sources_changed(&default, &changed));
        changed.channel = 0;
        changed.gpu = "/gpu-amd/1".into();
        assert!(sources_changed(&default, &changed));
    }
    #[test]
    fn shell_commands_route_only_to_the_interactive_window() {
        #[link(name = "user32")]
        extern "system" {
            fn SendMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
            fn PeekMessageW(
                msg: *mut Message,
                hwnd: Handle,
                first: u32,
                last: u32,
                flags: u32,
            ) -> i32;
        }
        run_window(true, |hwnd, _| {
            TASKBAR.set(0xc001);
            // SAFETY: exercise only this offscreen test window. No actual tray or USB.
            unsafe {
                let mut msg: Message = std::mem::zeroed();
                for (id, w, l, expected) in [
                    (0x10, 0, 0, HIDE),
                    (tray::CALLBACK, 1, 0x202, OPEN),
                    (tray::CALLBACK, 1, 0x205, MENU),
                    (tray::CALLBACK, 1, 0x405, GUIDANCE),
                ] {
                    SendMessageW(hwnd, id, w, l);
                    assert_ne!(PeekMessageW(&mut msg, hwnd, COMMAND, COMMAND, 1), 0);
                    assert_eq!(msg.wparam, expected);
                }
                MEASURING.set(true);
                SendMessageW(hwnd, tray::CALLBACK, 1, 0x205);
                assert_eq!(PeekMessageW(&mut msg, hwnd, COMMAND, COMMAND, 1), 0);
                MEASURING.set(false);
                TASKBAR.set(0);
            }
            Ok(())
        })
        .unwrap();
    }
}
