// SPDX-License-Identifier: MPL-2.0
//! Cross-component tests using only simulated hardware and offscreen windows.
use super::{polling::Snapshot, worker::State, *};
use crate::{
    hid::DisplayInfo,
    sensors::{tests::simulated, Preferences},
    NativeSample,
};
use std::time::{Duration, Instant};

pub(super) fn sample() -> Snapshot {
    let inv = simulated();
    let sel = inv.select(&Preferences::default(), [Some(11), Some(48), None]);
    Snapshot {
        sample: NativeSample {
            values: sel.values,
            shared: [false; 8],
            started: Instant::now(),
        },
        time: time::OffsetDateTime::now_utc(),
        inv,
        sel,
        display: DisplayInfo {
            state: "Compatible",
            conflict: None,
            candidates: vec![],
        },
        watts: Some(67.6),
        preview: false,
        failure: false,
    }
}

#[test]
fn settings_details_and_disabled_buttons_on_a_real_offscreen_window() {
    run_window(true, |hwnd, _| {
        let mut s = sample();
        let mut p = Preferences {
            portuguese: true,
            ..Default::default()
        };
        let state = State::default();
        let apply = |s: &Snapshot, p: &Preferences| {
            VIEW.with(|v| reports::fill(&mut v.borrow_mut(), p, Some(s), &state));
            COPIED.set(false);
            // SAFETY: all drawing stays offscreen and targets the current thread's window.
            unsafe {
                InvalidateRect(hwnd, null(), 0);
                UpdateWindow(hwnd);
            }
            assert!(COPIED.get());
        };
        unsafe {
            ShowWindow(hwnd, 4);
            ShowWindow(hwnd, 4);
        }
        apply(&s, &p);
        VIEW.with(|v| {
            let v = v.borrow();
            assert_eq!(v.status, "Envio desligado");
            assert_eq!(v.current[4], "1,2 s");
            assert_eq!(v.frame, "00 3D 37 0B 30 26 31 03 B6 00 43");
            assert!(v.ready);
        });
        assert!(frame::bounds(hwnd, Key::Send).is_some());
        let click = |key| {
            let r = frame::bounds(hwnd, key).unwrap();
            // SAFETY: MSG contains no Rust references. Exercise press, capture and release.
            let mut m: Message = unsafe { std::mem::zeroed() };
            m.window = hwnd;
            m.lparam = (((r.0 + r.2) / 2) | (((r.1 + r.3) / 2) << 16)) as isize;
            m.id = 0x201;
            assert!(frame::input(&m).is_none());
            m.id = 0x202;
            assert!(matches!(frame::input(&m),Some(frame::Input::Activate(k)) if k==key));
        };
        click(Key::Settings);
        VIEW.with(|v| v.borrow_mut().settings = true);
        apply(&s, &p);
        for i in 0..6 {
            click(Key::Selector(i));
        }
        click(Key::Details);
        VIEW.with(|v| {
            let mut v = v.borrow_mut();
            v.settings = false;
            v.details = true;
        });
        p.board = "missing".to_owned();
        s.sel = s.inv.select(&p, [Some(11), Some(48), None]);
        s.sample.values = s.sel.values;
        apply(&s, &p);
        assert!(frame::bounds(hwnd, Key::Send).is_none());
        click(Key::Resolve);
        VIEW.with(|v| assert_eq!(v.borrow().pending, Some(2)));
        s.sample.started -= Duration::from_secs(6);
        apply(&s, &p);
        VIEW.with(|v| {
            let v = v.borrow();
            assert_eq!(v.values, [None; 8]);
            assert_eq!(v.frame, "Indisponível");
            assert!(!v.ready && !v.live);
        });
        Ok(())
    })
    .unwrap();
}

#[test]
fn exported_report_uses_exact_validated_sources_and_redacts_home() {
    let mut s = sample();
    let home = std::env::var("USERPROFILE").unwrap();
    s.inv.warnings.push(format!(r"{home}\driver"));
    let report = reports::report(&s, &State::default());
    assert_eq!(report["sources"]["gpuTempC"], "dgpu");
    assert_eq!(report["readings"]["fanRpm"], 950);
    assert_eq!(report["boardSelection"], "automatic");
    assert_eq!(report["warnings"][0], r"%USERPROFILE%\driver");
    assert_eq!(report["readings"]["source"], "CoolerSync / sensors");
    s.preview = true;
    let preview = reports::report(&s, &State::default());
    assert_eq!(preview["readings"]["synthetic"], true);
    assert!(!s.ready());
}

#[test]
fn preview_replays_saved_tree_without_access_to_output() {
    let s = sample();
    let obj = reports::record(&s);
    let path = std::env::temp_dir().join(format!(
        "CoolerSync-replay-test-{}.json",
        std::process::id()
    ));
    let mut file = std::fs::File::create_new(&path).unwrap();
    serde_json::to_writer(&mut file, &serde_json::json!({"sample":obj})).unwrap();
    drop(file);
    let (import, root) = crate::shared::read_tree(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(import.values, s.sel.values);
    let inv: crate::sensors::Inventory =
        serde_json::from_value(root["sample"]["Hardware"].clone()).unwrap();
    let selected = inv.select(&Preferences::default(), [Some(11), Some(48), None]);
    assert_eq!(selected.sources, s.sel.sources);
    assert_eq!(selected.values, s.sel.values);
}

/// Optional cross-language validation. The reference must be running with
/// automatic sources and primary channel, and must have eight fresh values.
/// No hardware access or output. Never save the inventory as a test fixture.
#[test]
#[ignore = "requires an active C# dashboard with automatic sensor settings"]
fn compare_live_csharp_selection() {
    let file = std::path::PathBuf::from(std::env::var_os("COOLERSYNC_CSHARP_STATUS").unwrap());
    let (expected, root) = crate::shared::read_tree(&file).expect("fresh C# status");
    let reference = &root["sample"];
    let hardware = &reference["Hardware"];
    let inv: crate::sensors::Inventory = serde_json::from_value(hardware.clone()).unwrap();
    let n = expected.values;
    assert!(n.iter().all(Option::is_some));
    let rapl = if hardware["Sources"]["cpuPowerW"] == "Windows/RAPL_Package0_PKG" {
        n[7]
    } else {
        None
    };
    let sel = inv.select(&Preferences::default(), [n[2], n[3], rapl]);
    assert_eq!(sel.values, n);
    assert_eq!(
        serde_json::to_value(&sel.sources).unwrap(),
        hardware["Sources"]
    );
    assert_eq!(sel.fan_names[0], hardware["FanA"]);
    assert_eq!(sel.fan_names[1], hardware["FanB"]);
    let frame = crate::packet(n)
        .unwrap()
        .map(|b| format!("{b:02X}"))
        .join(" ");
    assert_eq!(frame, reference["Frame"]);
}
