// SPDX-License-Identifier: MPL-2.0
//! A modal menu or file dialog must not block the one-second hardware loop.
//! Only the newest complete result is queued, regardless of UI latency.
use super::{
    polling::{Mode, Poller, Snapshot},
    Handle,
};
use crate::{hid, sensors::Preferences};
use std::{
    io,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use time::OffsetDateTime;

pub(super) const RESULT: u32 = 0x8000 + 214;
#[derive(Default, Clone)]
pub(super) struct State {
    pub enabled: bool,
    pub active: bool,
    pub sent: u64,
    pub last: Option<OffsetDateTime>,
    pub error: Option<&'static str>,
}

#[derive(Default)]
struct Output {
    state: State,
    session: Option<hid::Session>,
    consecutive: u8,
    tries: u8,
}
impl Output {
    fn arm(&mut self, enable: bool) {
        self.session = None;
        self.consecutive = 0;
        self.tries = 0;
        self.state.enabled = enable;
        self.state.active = false;
        self.state.error = None;
    }
    fn update(&mut self, s: &Snapshot) -> Result<bool, &'static str> {
        if !self.state.enabled {
            return Ok(false);
        }
        if s.preview {
            return Err("Read-only preview");
        }
        if s.failure {
            return Err("The sensor provider is unavailable.");
        }
        if !s.ready() {
            self.consecutive = 0;
            if let Some(session) = &self.session {
                session.check_running()?;
                if !s.display.compatible() {
                    return Err(s.display.hint());
                }
            }
            // Keep a reserved, previously verified session paused on a partial
            // reading. No partial, old, or imported packet ever enters send().
            self.state.active = false;
            if self.session.is_none() {
                if s.sel.pending.is_some() && s.display.compatible() {
                    self.tries = 0;
                } else {
                    self.tries = self.tries.saturating_add(1);
                }
                if self.tries >= 25 {
                    return Err(if s.display.compatible() {
                        "Waiting for valid readings."
                    } else {
                        s.display.hint()
                    });
                }
            }
            return Ok(false);
        }
        self.consecutive = self.consecutive.saturating_add(1);
        if self.consecutive < 3 {
            return Ok(false);
        }
        if self.session.is_none() {
            self.session = Some(hid::Session::begin(self.state.enabled)?);
        }
        if let Some(session) = &mut self.session {
            session.send(&s.sample)?;
            self.state.sent += 1;
            self.state.last = Some(OffsetDateTime::now_utc());
            self.state.active = true;
            return Ok(true);
        }
        Ok(false)
    }
}

pub(super) struct Update {
    pub generation: u64,
    pub snapshot: Snapshot,
    pub state: State,
    pub sent: bool,
}

enum Command {
    Preferences(u64, Preferences, bool),
    Sending(u64, bool),
    Quit,
}
type Slot = Arc<Mutex<Option<Update>>>;
pub(super) struct Worker {
    tx: Sender<Command>,
    join: Option<JoinHandle<()>>,
    slot: Slot,
    pub generation: u64,
}

impl Worker {
    pub fn start(hwnd: Handle, mode: Mode, p: Preferences, send: bool) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let slot = Slot::default();
        let results = slot.clone();
        let window = hwnd as usize;
        let join = thread::Builder::new()
            .name("CoolerSync sensors".into())
            .spawn(move || {
                let mut poller = Poller::new(mode);
                run(&mut poller, p, send, rx, |update| {
                    let notify = results.lock().unwrap().replace(update).is_none();
                    // SAFETY: only a scalar wake-up is posted. Drop joins this thread
                    // before the creating thread destroys the window.
                    !notify || unsafe { PostMessageW(window as Handle, RESULT, 0, 0) != 0 }
                });
            })?;
        Ok(Self {
            tx,
            join: Some(join),
            slot,
            generation: 0,
        })
    }
    pub fn take(&self) -> Option<Update> {
        self.slot
            .lock()
            .unwrap()
            .take()
            .filter(|u| u.generation == self.generation)
    }
    pub fn configure(&mut self, p: &Preferences, reset: bool) {
        self.generation += 1;
        let _ = self
            .tx
            .send(Command::Preferences(self.generation, p.clone(), reset));
    }
    pub fn sending(&mut self, value: bool) {
        self.generation += 1;
        let _ = self.tx.send(Command::Sending(self.generation, value));
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Quit);
        if let Some(thread) = self.join.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    poller: &mut Poller,
    mut prefs: Preferences,
    send: bool,
    rx: Receiver<Command>,
    mut notify: impl FnMut(Update) -> bool,
) {
    let mut output = Output::default();
    output.arm(send);
    let mut generation = 0;
    let mut deadline = Instant::now();
    loop {
        let command = match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                deadline = Instant::now() + Duration::from_millis(prefs.interval.into());
                let snapshot = poller.poll(&prefs);
                // A stop, exit or configuration request may have arrived during a slow
                // driver call. A superseded frame cannot be used for output.
                if let Ok(command) = rx.try_recv() {
                    Some(command)
                } else {
                    let sent = output.update(&snapshot).unwrap_or_else(|e| {
                        output.arm(false);
                        output.state.error = Some(e);
                        false
                    });
                    if !notify(Update {
                        generation,
                        snapshot,
                        state: output.state.clone(),
                        sent,
                    }) {
                        return;
                    }
                    None
                }
            }
        };
        match command {
            None => continue,
            Some(Command::Quit) => return,
            Some(Command::Sending(id, value)) => {
                generation = id;
                output.arm(value);
            }
            Some(Command::Preferences(id, p, reset)) => {
                if reset {
                    output.arm(output.state.enabled);
                }
                prefs = p;
                generation = id;
            }
        }
        deadline = Instant::now();
    }
}

#[link(name = "user32")]
extern "system" {
    fn PostMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_discard_warmup_without_losing_counts() {
        let mut out = Output::default();
        out.arm(true);
        out.consecutive = 2;
        out.state.sent = 5;
        out.arm(true);
        assert_eq!(out.consecutive, 0);
        assert_eq!(out.state.sent, 5);
        assert!(!out.state.active);
    }

    #[test]
    fn blocked_inputs_never_reach_usb_warmup() {
        let mut output = Output::default();
        let mut s = super::super::tests::sample();
        assert_eq!(output.update(&s), Ok(false));
        output.arm(true);
        assert_eq!(output.update(&s), Ok(false));
        assert_eq!(output.update(&s), Ok(false));
        s.sample.started -= Duration::from_secs(6);
        assert_eq!(output.update(&s), Ok(false));
        assert_eq!(output.consecutive, 0);
        s = super::super::tests::sample();
        s.sample.shared[0] = true;
        assert_eq!(output.update(&s), Ok(false));
        assert_eq!(output.consecutive, 0);
        s.sample.shared[0] = false;
        s.preview = true;
        assert!(output.update(&s).is_err());
        s.preview = false;
        s.failure = true;
        assert!(output.update(&s).is_err());
        s.failure = false;
        s.display.state = "No supported display";
        output.arm(true);
        for _ in 0..24 {
            assert_eq!(output.update(&s), Ok(false));
        }
        assert!(output.update(&s).is_err());
        assert_eq!(output.state.sent, 0);
        assert!(output.session.is_none());
    }
}
