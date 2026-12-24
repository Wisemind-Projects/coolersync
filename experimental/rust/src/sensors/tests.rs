// SPDX-License-Identifier: MPL-2.0
//! Same simulated hardware as Source/app/src/CompatibilityTests.cs.
use super::*;

const COUNTERS: [Option<u32>; 3] = [Some(11), Some(48), None];

fn sensor(kind: &str, id: &str, name: &str, value: f64, device: &str, model: &str) -> Reading {
    Reading {
        kind: kind.into(),
        id: id.into(),
        name: name.into(),
        value: Some(value),
        device: device.into(),
        model: model.into(),
    }
}

pub(crate) fn simulated() -> Inventory {
    let mut inv = Inventory::default();
    for (kind, id, name, value, device, model) in [
        ("cpu", "die", "Core (Tctl/Tdie)", 61., "/amdcpu/0", "Ryzen"),
        ("cpu", "other", "CCD1 (Tdie)", 52., "/amdcpu/0", "Ryzen"),
        ("power", "watts", "Package", 67.6, "/amdcpu/0", "Ryzen"),
        ("gpu", "igpu", "GPU Core", 51., "/gpu-intel/0", "Intel"),
        ("load", "usage1", "D3D 3D", 17., "/gpu-intel/0", "Intel"),
        (
            "gpu",
            "hotspot",
            "GPU Hot Spot",
            88.,
            "/gpu-amd/0",
            "Radeon",
        ),
        ("gpu", "dgpu", "GPU Core", 55., "/gpu-amd/0", "Radeon"),
        ("load", "usage2", "GPU Core", 49., "/gpu-amd/0", "Radeon"),
        ("board", "vrm", "VRM", 69., "/board", "Model"),
        ("board", "system", "System", 38., "/board", "Model"),
        ("fan", "pump", "AIO Pump", 2300., "/board", "Model"),
        ("fan", "cpu", "CPU Fan", 950., "/board", "Model"),
    ] {
        inv.add(sensor(kind, id, name, value, device, model));
    }
    inv
}

#[test]
fn ryzen_radeon_and_manual_igpu() {
    let inv = simulated();
    let mut p = Preferences::default();
    let s = inv.select(&p, COUNTERS);
    assert_eq!(s.values, [61, 55, 11, 48, 38, 49, 950, 67].map(Some));
    assert_eq!(s.graphics, "Radeon");
    assert_eq!(s.fan_names, ["CPU", "AIO Pump"]);
    assert_eq!(s.fan_rpm, [Some(950), Some(2300)]);
    assert_eq!(s.sources["cpuPowerW"], "watts");
    assert_eq!(s.sources["gpuTempC"], "dgpu");
    assert_eq!(s.pending, None);
    p.channel = 1;
    let alt = inv.select(&p, COUNTERS);
    assert_eq!(alt.sources["fanRpm"], "pump");
    assert_eq!(alt.values[6], Some(2300));
    for (k, index) in [(0, 1), (1, 2), (2, 1), (3, 1)] {
        p = p.choices(k, &inv)[index].next.clone();
    }
    assert_eq!(p.channel, 0);
    let manual = inv.select(&p, COUNTERS);
    assert_eq!(manual.values, [52, 51, 11, 48, 69, 17, 2300, 67].map(Some));
    assert_eq!(manual.board_selection, "manual");
    assert_eq!(p.current(0, &inv, &manual), "Intel");
}

#[test]
fn missing_manual_devices_stay_missing_and_guide_in_priority_order() {
    let inv = simulated();
    let mut p = Preferences {
        gpu: "gone".into(),
        cpu: "gone".into(),
        board: "gone".into(),
        fan: "gone".into(),
        ..Default::default()
    };
    for k in [2, 1, 3, 0] {
        let s = inv.select(&p, COUNTERS);
        assert_eq!(s.pending, Some(k));
        assert_eq!(s.values[[1, 0, 4, 6][k]], None);
        assert_eq!(p.current(k, &inv, &s), "Saved source unavailable");
        p = p.choices(k, &inv)[0].next.clone();
    }
    assert_eq!(inv.select(&p, COUNTERS).pending, None);
}

#[test]
fn unlabeled_temperature_needs_manual_source_even_at_same_value() {
    let mut inv = simulated();
    inv.sensors.retain(|r| r.kind != "board");
    for (i, v) in [(0, 36.), (1, 41.), (2, 44.), (4, 49.), (5, 36.)] {
        inv.add(sensor(
            "board",
            &format!("board/temperature/{i}"),
            &format!("Temperature #{}", i + 1),
            v,
            "/board",
            "Controller",
        ));
    }
    let p = Preferences::default();
    let s = inv.select(&p, COUNTERS);
    assert_eq!(s.values[4], None);
    assert_eq!(s.board_selection, "choice-required");
    assert_eq!(p.current(2, &inv, &s), "Choose source");
    let choices = p.choices(2, &inv);
    assert_eq!(choices.len(), 6);
    assert_eq!(choices[4].label, "Temperature #5  ·  49 °C  ·  /board");
    let raw = serde_json::to_string(&choices[4].next).unwrap();
    let saved = Preferences::decode(&raw).unwrap();
    let s = inv.select(&saved, COUNTERS);
    assert_eq!(s.values[4], Some(49));
    assert_eq!(s.sources["boardTempC"], "board/temperature/4");
    inv.sensors.retain(|r| r.id != saved.board);
    assert_eq!(
        inv.select(&saved, COUNTERS).board_selection,
        "saved-unavailable"
    );
    for (name, id, value, expected) in [
        ("MB_TEMP", "mb", 37., Some(37)),
        ("MB Temp", "mb2", 42., None),
        ("System", "sys", 38.5, Some(38)),
        ("board", "secondary", 42., Some(38)),
    ] {
        inv.add(sensor("board", id, name, value, "/board", "Controller"));
        assert_eq!(inv.select(&p, COUNTERS).values[4], expected);
    }
}

#[test]
fn package_power_tracks_the_selected_socket() {
    let mut inv = Inventory::default();
    for (i, t, w) in [(0, 44., 41.), (1, 53., 65.)] {
        let device = format!("/intelcpu/{i}");
        inv.add(sensor(
            "cpu",
            &format!("cpu{i}"),
            "CPU Package",
            t,
            &device,
            "Core",
        ));
        inv.add(sensor(
            "power",
            &format!("power{i}"),
            "CPU Package",
            w,
            &device,
            "Core",
        ));
    }
    let mut p = Preferences::default();
    let rapl = [None, None, Some(29)];
    let s = inv.select(&p, rapl);
    assert_eq!(s.values[7], Some(29));
    assert_eq!(s.sources["cpuPowerW"], "Windows/RAPL_Package0_PKG");
    p.cpu = "cpu1".into();
    let s = inv.select(&p, rapl);
    assert_eq!(s.values[0], Some(53));
    assert_eq!(s.values[7], Some(65));
    assert_eq!(s.sources["cpuPowerW"], "power1");
    inv.sensors.retain(|r| r.id != "power1");
    assert_eq!(inv.select(&p, rapl).values[7], None);
}

#[test]
fn nvml_fallback_requires_a_complete_matching_gpu_pair() {
    let mut inv = Inventory::default();
    inv.add(sensor(
        "gpu",
        "gpu",
        "GPU Core",
        37.,
        "/gpu-nvidia/0",
        "GeForce",
    ));
    inv.add(sensor(
        "load",
        "usage",
        "GPU Core",
        0.,
        "/gpu-nvidia/1",
        "GeForce",
    ));
    assert!(inv.needs_nvml(""));
    assert!(!inv.needs_nvml("/gpu-nvidia/0"));
    let p = Preferences::default();
    assert_eq!(inv.select(&p, COUNTERS).values[5], None);
    inv.add(sensor(
        "load",
        "zero",
        "GPU Core",
        0.,
        "/gpu-nvidia/0",
        "GeForce",
    ));
    assert!(!inv.needs_nvml(""));
    assert!(inv.needs_nvml("nvml/1"));
    let s = inv.select(&p, [Some(30), Some(40), Some(29)]);
    assert_eq!(
        s.values,
        [
            None,
            Some(37),
            Some(30),
            Some(40),
            None,
            Some(0),
            None,
            Some(29)
        ]
    );
}

#[test]
fn malformed_values_mark_only_the_affected_readings_unavailable() {
    let mut inv = simulated();
    inv.sensors
        .retain(|r| !matches!(r.kind.as_str(), "board" | "fan" | "power"));
    inv.add(sensor(
        "board",
        "bad",
        "System",
        f64::NAN,
        "/board",
        "Model",
    ));
    inv.add(sensor("fan", "bad2", "CPU Fan", -1., "/board", "Model"));
    inv.add(sensor(
        "power",
        "bad3",
        "Package",
        f64::INFINITY,
        "/amdcpu/0",
        "Ryzen",
    ));
    let p = Preferences::default();
    assert!(!p.choices(2, &inv)[1].enabled);
    let s = inv.select(&p, COUNTERS);
    assert_eq!(
        s.values,
        [
            Some(61),
            Some(55),
            Some(11),
            Some(48),
            None,
            Some(49),
            None,
            None
        ]
    );
    assert!(crate::packet(s.values).is_none());
    let raw = serde_json::json!({"PawnIORegistered":true,"Sensors":[
        {"Kind":"fan","Value":30000},{"Kind":"load","Value":101},
        {"Kind":"power","Value":1001},{"Kind":"cpu","Value":151}
    ]});
    let de: Inventory = serde_json::from_value(raw).unwrap();
    assert_eq!(de.pawn_io_registered, Some(true));
    assert!(de.sensors.iter().all(|r| r.value.is_none()));
}

#[test]
fn preferences_migrate_only_retired_ids_and_reject_invalid_settings() {
    let saved = Preferences::decode(r#"{"Cpu":"direct/cpu","Board":"direct/system","Fan":"direct/cpufan","Gpu":"/gpu-intel/0","Interval":2000,"AutoSend":false}"#).unwrap();
    assert_eq!(
        saved,
        Preferences {
            gpu: "/gpu-intel/0".into(),
            interval: 2000,
            auto_send: Some(false),
            ..Default::default()
        }
    );
    assert_eq!(Preferences::decode("{}"), Some(Preferences::default()));
    assert_eq!(Preferences::default().auto_send, None);
    for raw in [
        r#"{"Interval":100,"AutoSend":true}"#,
        r#"{"Channel":2}"#,
        r#"{"AutoSend":"yes"}"#,
        "null",
        "",
    ] {
        assert!(Preferences::decode(raw).is_none());
    }
    let p = Preferences {
        portuguese: true,
        fan: "gone".into(),
        channel: 1,
        ..Default::default()
    };
    let inv = simulated();
    assert_eq!(p.choices(0, &inv).len(), 3);
    assert_eq!(p.choices(0, &inv)[0].label, "Automático");
    let choices = p.choices(4, &inv);
    assert_eq!(choices.len(), 4);
    assert_eq!(choices[1].label, "1,2 s");
    assert!(choices[1].checked);
    let enabled = &p.choices(5, &inv)[1].next;
    assert_eq!(enabled.auto_send, Some(true));
    assert_eq!(
        Preferences::decode(&serde_json::to_string(enabled).unwrap()).as_ref(),
        Some(enabled)
    );
}
