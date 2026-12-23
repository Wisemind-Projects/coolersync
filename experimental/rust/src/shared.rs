// SPDX-License-Identifier: MPL-2.0
//! Read the current sample only. Never retain a shared value across ticks.
use crate::{Values, FIELDS};
use serde_json::Value;
use std::{fs::File, io::Read, path::Path};
use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};

pub fn read(path: &Path) -> Option<Values> {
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
    decode(&root, OffsetDateTime::now_utc())
}

fn decode(root: &Value, now: OffsetDateTime) -> Option<Values> {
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
    Some(std::array::from_fn(|i| {
        let value = u32::try_from(info[FIELDS[i]].as_u64()?).ok()?;
        ranges[i].contains(&value).then_some(value)
    }))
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
            Some([Some(42), None, None, Some(0), None, None, None, None])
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
}
