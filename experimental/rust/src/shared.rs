// SPDX-License-Identifier: MPL-2.0
//! Read the current sample only. Never retain a shared value across ticks.
use crate::{Values, FIELDS};
use serde_json::Value;
use std::{fs::File, io::Read, path::Path};
use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};

#[derive(Debug, PartialEq)]
pub(super) struct Imported {
    pub values: Values,
    pub cpu_is_package_zero: bool,
}

pub(super) fn read(path: &Path) -> Option<Imported> {
    read_tree(path).map(|(sample, _)| sample)
}

pub(super) fn read_tree(path: &Path) -> Option<(Imported, Value)> {
    const LIMIT: u64 = 1 << 20;
    let mut data = Vec::new();
    File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() > LIMIT as usize {
        return None;
    }
    let root = serde_json::from_slice::<Value>(&data).ok()?;
    Some((decode(&root, OffsetDateTime::now_utc())?, root))
}

fn source_device<'a>(hardware: &'a Value, field: &str, kind: &str) -> Option<&'a str> {
    let id = hardware["Sources"][field]
        .as_str()
        .filter(|s| !s.is_empty())?;
    let mut sensors = hardware["Sensors"]
        .as_array()?
        .iter()
        .filter(|s| s["Id"] == id);
    let sensor = sensors.next()?;
    if sensors.next().is_some() || sensor["Kind"] != kind {
        return None;
    }
    sensor["Device"].as_str().filter(|s| !s.trim().is_empty())
}

fn decode(root: &Value, now: OffsetDateTime) -> Option<Imported> {
    let info = root.get("sample")?.get("T")?;
    if info["synthetic"] != false || info["source"] != "CoolerSync / sensors" {
        return None;
    }
    let stamp = info["capturedUtc"].as_str()?;
    if !stamp.ends_with('Z') {
        return None;
    }
    let age = now - OffsetDateTime::parse(stamp, &Rfc3339).ok()?;
    if !(Duration::ZERO..=Duration::seconds(5)).contains(&age) {
        return None;
    }
    let ranges = [
        1..=150,
        1..=150,
        0..=100,
        0..=100,
        1..=150,
        0..=100,
        1..=29999,
        0..=1000,
    ];
    let mut values: Values = std::array::from_fn(|i| {
        let value = u32::try_from(info[FIELDS[i]].as_u64()?).ok()?;
        ranges[i].contains(&value).then_some(value)
    });

    // C# can select a CPU by sensor ID. Package 0 is the only socket
    // represented by the Windows energy counter on both sides.
    let hardware = &root["sample"]["Hardware"];
    let cpu = source_device(hardware, "cpuTempC", "cpu");
    let cpu_is_package_zero = cpu.is_some_and(|device| device.ends_with("/0"));
    if values[0].is_some() && values[7].is_some() {
        let paired = if hardware["Sources"]["cpuPowerW"] == "Windows/RAPL_Package0_PKG" {
            cpu_is_package_zero
        } else {
            cpu.is_some() && source_device(hardware, "cpuPowerW", "power") == cpu
        };
        if !paired {
            values[7] = None;
        }
    }
    Some(Imported {
        values,
        cpu_is_package_zero,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reject_old_future_synthetic_or_unknown_sources() {
        let mut root = json!({"sample":{"T":{
            "capturedUtc":"2026-01-01T00:00:00.1234567Z","synthetic":false,
            "source":"CoolerSync / sensors","cpuTempC":42,"fanRpm":0,"gpuLoadPercent":101,
            "boardTempC":-1,"memoryLoadPercent":0,"cpuPowerW":"99"
        }}});
        let now = OffsetDateTime::parse("2026-01-01T00:00:00.1234567Z", &Rfc3339).unwrap();
        assert_eq!(
            decode(&root, now + Duration::seconds(5)),
            Some(Imported {
                values: [Some(42), None, None, Some(0), None, None, None, None],
                cpu_is_package_zero: false,
            })
        );
        assert!(decode(&root, now + Duration::milliseconds(5001)).is_none());
        assert!(decode(&root, now - Duration::milliseconds(1)).is_none());
        root["sample"]["T"]["synthetic"] = json!(true);
        assert!(decode(&root, now).is_none());
        root["sample"]["T"]["synthetic"] = json!(false);
        root["sample"]["T"]["source"] = json!("other");
        assert!(decode(&root, now).is_none());
        assert!(decode(&json!({"sample":null}), now).is_none());
    }

    #[test]
    fn pair_package_power_with_the_selected_temperature_source() {
        let now = OffsetDateTime::parse("2026-01-01T00:00:00Z", &Rfc3339).unwrap();
        let mut root = json!({"sample":{
            "T":{"capturedUtc":"2026-01-01T00:00:00Z","synthetic":false,
                "source":"CoolerSync / sensors","cpuTempC":42,"cpuPowerW":65},
            "Hardware":{
                "Sources":{"cpuTempC":"second","cpuPowerW":"power"},
                "Sensors":[
                    {"Id":"first","Kind":"cpu","Device":"/intelcpu/0"},
                    {"Id":"second","Kind":"cpu","Device":"/intelcpu/1"},
                    {"Id":"power","Kind":"power","Device":"/intelcpu/1"}
                ]
            }
        }});
        let mut native = [None; 8];
        native[7] = Some(29);
        let check = |root: &Value, native: Values| {
            let (row, flags) = crate::combine(native, decode(root, now));
            assert_eq!(row[0], Some(42));
            (row[7], flags[7])
        };
        assert_eq!(check(&root, native), (Some(65), true));
        root["sample"]["Hardware"]["Sources"]["cpuPowerW"] = json!("Windows/RAPL_Package0_PKG");
        assert_eq!(check(&root, native), (None, false));
        root["sample"]["Hardware"]["Sources"]["cpuTempC"] = json!("first");
        assert_eq!(check(&root, native), (Some(29), false));
        assert_eq!(check(&root, [None; 8]), (Some(65), true));
        root["sample"]["Hardware"]["Sources"]["cpuPowerW"] = json!("power");
        assert_eq!(check(&root, [None; 8]), (None, false));
        root["sample"]["Hardware"]["Sources"]["cpuTempC"] = json!("unknown");
        assert_eq!(check(&root, native), (None, false));
        root["sample"]["Hardware"] = Value::Null;
        assert_eq!(check(&root, native), (None, false));
    }
}
