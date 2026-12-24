// SPDX-License-Identifier: MPL-2.0
//! No Win32 calls, event registration or hardware access.
use super::*;
use std::cell::{Cell, RefCell};

const PATH: &str = r"\\?\HID#VID_AA88&PID_8666#one";

fn list(paths: &[&str]) -> Vec<u16> {
    paths
        .iter()
        .flat_map(|s| s.encode_utf16().chain([0]))
        .chain([0])
        .collect()
}

struct Fake {
    now: Cell<Instant>,
    open_delay: Duration,
    stop_after_open: bool,
    stopped: Cell<bool>,
    taken: bool,
    conflict: bool,
    paths: Vec<u16>,
    profile: Profile,
    metadata: Cell<usize>,
    exclusive: Cell<usize>,
    writes: RefCell<Vec<[u8; 11]>>,
    written: u32,
}

impl Fake {
    fn new() -> Self {
        Self {
            now: Cell::new(Instant::now()),
            open_delay: Duration::ZERO,
            stop_after_open: false,
            stopped: Cell::new(false),
            taken: false,
            conflict: false,
            paths: list(&["unrelated", PATH]),
            profile: DISPLAY,
            metadata: Cell::new(0),
            exclusive: Cell::new(0),
            writes: RefCell::default(),
            written: 11,
        }
    }
    fn sample(&self) -> NativeSample {
        NativeSample {
            started: self.now.get(),
            values: [51, 42, 66, 48, 40, 4, 1215, 34].map(Some),
            shared: [false; 8],
        }
    }
}

impl Backend for Fake {
    type Signal = ();
    type Device = Access;
    fn reserve(&self) -> Check<()> {
        if self.taken {
            Err("busy")
        } else {
            Ok(())
        }
    }
    fn ensure_running(&self, _: &()) -> Check<()> {
        if self.stopped.get() {
            Err("stopped")
        } else {
            Ok(())
        }
    }
    fn interfaces(&self) -> Check<Vec<u16>> {
        Ok(self.paths.clone())
    }
    fn conflicts(&self) -> Check<()> {
        if self.conflict {
            Err("conflict")
        } else {
            Ok(())
        }
    }
    fn open(&self, path: &[u16], access: Access) -> Check<(Access, Profile, u16)> {
        assert_eq!(path, PATH.encode_utf16().chain([0]).collect::<Vec<_>>());
        match access {
            Access::Metadata => self.metadata.set(self.metadata.get() + 1),
            Access::Exclusive => {
                self.exclusive.set(self.exclusive.get() + 1);
                self.now.set(self.now.get() + self.open_delay);
                self.stopped.set(self.stop_after_open);
            }
        }
        Ok((access, self.profile, 0x0100))
    }
    fn write(&self, device: &Access, report: &[u8; 11]) -> Check<u32> {
        assert!(*device == Access::Exclusive);
        self.writes.borrow_mut().push(*report);
        Ok(self.written)
    }
    fn now(&self) -> Instant {
        self.now.get()
    }
}

fn start() -> Active<Fake> {
    Active::begin(true, || Ok(Fake::new())).unwrap()
}

#[test]
fn consent_and_session_reservation_are_required() {
    assert!(Active::<Fake>::begin(false, || panic!("unexpected load")).is_err());
    let fake = Fake {
        taken: true,
        ..Fake::new()
    };
    assert!(Active::begin(true, || Ok(fake)).is_err());
}

#[test]
fn preflight_only_opens_for_metadata_then_one_exact_report() {
    let session = start();
    assert_eq!(session.io.metadata.get(), 1);
    assert_eq!(session.io.exclusive.get(), 0);
    assert!(session.io.writes.borrow().is_empty());
    let sample = session.io.sample();
    session.io.now.set(sample.started + Duration::from_secs(5));
    session.send(&sample).unwrap();
    assert_eq!(session.io.exclusive.get(), 1);
    assert_eq!(
        session.io.writes.borrow().as_slice(),
        &[[0, 51, 42, 66, 48, 40, 4, 4, 0xbf, 0, 34]]
    );
}

#[test]
fn reject_invalid_readings_before_exclusive_access() {
    let session = start();
    for i in 0..8 {
        let mut sample = session.io.sample();
        sample.shared[i] = true;
        assert!(session.send(&sample).is_err());
        sample.shared[i] = false;
        sample.values[i] = None;
        assert!(session.send(&sample).is_err());
        sample.values[i] = Some(u32::MAX);
        assert!(session.send(&sample).is_err());
    }
    let mut sample = session.io.sample();
    sample.started += Duration::from_secs(1);
    assert!(session.send(&sample).is_err());
    session
        .io
        .now
        .set(sample.started + Duration::from_millis(5001));
    assert!(session.send(&sample).is_err());
    assert_eq!(session.io.exclusive.get(), 0);
    assert!(session.io.writes.borrow().is_empty());
}

#[test]
fn require_a_single_unchanged_interface_and_no_conflicts() {
    let mut session = start();
    for paths in [
        list(&[]),
        list(&["other"]),
        list(&[PATH, PATH]),
        list(&["vid_aa88&pid_8666#two"]),
    ] {
        session.io.paths = paths;
        assert!(session.send(&session.io.sample()).is_err());
    }
    session.io.paths = list(&[PATH]);
    session.io.conflict = true;
    assert!(session.send(&session.io.sample()).is_err());
    assert_eq!(session.io.exclusive.get(), 0);
    assert!(session.io.writes.borrow().is_empty());
}

#[test]
fn check_all_descriptor_fields_again_on_the_exclusive_handle() {
    let mut session = start();
    for profile in [
        Profile { vid: 0, ..DISPLAY },
        Profile { pid: 0, ..DISPLAY },
        Profile {
            usage: 9,
            ..DISPLAY
        },
        Profile { page: 3, ..DISPLAY },
        Profile {
            input: 0,
            ..DISPLAY
        },
        Profile {
            output: 24,
            ..DISPLAY
        },
        Profile {
            feature: 1,
            ..DISPLAY
        },
    ] {
        session.io.profile = profile;
        assert!(session.send(&session.io.sample()).is_err());
    }
    assert_eq!(session.io.exclusive.get(), 7);
    assert!(session.io.writes.borrow().is_empty());
}

#[test]
fn stop_or_expiry_during_open_blocks_the_write() {
    let mut session = start();
    session.io.stop_after_open = true;
    assert!(session.send(&session.io.sample()).is_err());
    assert!(session.io.writes.borrow().is_empty());
    let mut session = start();
    session.io.open_delay = Duration::from_secs(6);
    assert!(session.send(&session.io.sample()).is_err());
    assert!(session.io.writes.borrow().is_empty());
}

#[test]
fn no_retry_on_short_write() {
    let mut session = start();
    session.io.written = 10;
    assert!(session.send(&session.io.sample()).is_err());
    assert_eq!(session.io.writes.borrow().len(), 1);
}

#[test]
fn diagnostics_preserve_incompatible_descriptors_but_never_paths() {
    let mut io = Fake::new();
    io.profile.output = 24;
    let d = describe(&io).unwrap();
    assert_eq!(d.state, "Incompatible HID");
    assert_eq!(d.candidates[0]["OutputBytes"], 24);
    assert_eq!(d.candidates[0]["Version"], "0100");
    assert!(!serde_json::to_string(&d.candidates)
        .unwrap()
        .contains("one"));
    io.paths = list(&[PATH, PATH]);
    assert_eq!(describe(&io).unwrap().state, "Multiple displays");
    assert_eq!(io.exclusive.get(), 0);
    assert!(io.writes.borrow().is_empty());
}
