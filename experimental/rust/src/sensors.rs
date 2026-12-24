// SPDX-License-Identifier: MPL-2.0
//! Per-sample hardware selection, shared by the native and compatibility providers.
//! Identifiers are case-sensitive. A saved sensor must never silently switch devices.
mod preferences;
mod registry;
#[cfg(test)]
pub(crate) mod tests;

use crate::Values;
pub(crate) use preferences::Preferences;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const CPU: &[&str] = &[
    "CPU Package",
    "Core (Tctl/Tdie)",
    "Core (Tdie)",
    "CPU (Tctl/Tdie)",
    "Core (Tctl)",
    "CPU Cores",
    "Core Max",
    "CPU Core",
    "CPU",
    "Package",
];
const POWER: &[&str] = &[
    "CPU Package",
    "CPU Package Power",
    "Package",
    "Package Power",
    "CPU PPT",
];
const GPU: &[&str] = &[
    "GPU Core",
    "GPU Temperature",
    "Core",
    "GPU",
    "GPU Edge",
    "GPU Core Temperature",
];
const LOAD: &[&str] = &[
    "GPU Core",
    "D3D 3D",
    "GPU 3D",
    "GPU Utilization",
    "GPU Total",
    "GPU",
    "3D",
];
const BOARD: &[&str] = &[
    "Motherboard",
    "Mainboard",
    "System",
    "Board",
    "SYSTIN",
    "System 1",
    "System #1",
    "Motherboard Temperature",
    "System Temperature",
    "Mainboard Temperature",
    "Board Temperature",
    "System Temp",
    "Motherboard Temp",
    "Mainboard Temp",
    "Board Temp",
    "MB Temp",
    "MB Temperature",
    "MB",
];
const PRIMARY: &[&str] = &[
    "CPU Fan",
    "CPU",
    "CPU Fan #1",
    "CPU Fan 1",
    "CPU_FAN",
    "AIO Pump",
    "Pump Fan",
    "Pump",
];
const SECONDARY: &[&str] = &[
    "System Fan 1",
    "System #1",
    "System 1",
    "Chassis Fan #1",
    "Chassis #1",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(crate) struct Reading {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub value: Option<f64>,
    pub device: String,
    pub model: String,
}

impl Reading {
    // Preserve unavailable sensors in reports and in the source menu.
    fn validated(mut self) -> Self {
        self.value = self.value.filter(|&v| {
            v.is_finite()
                && match self.kind.as_str() {
                    "power" => v > 0.0 && v <= 1000.0,
                    "load" => (0.0..=100.0).contains(&v),
                    "fan" => v > 0.0 && v < 30000.0,
                    "cpu" | "board" | "gpu" => v > 0.0 && v <= 150.0,
                    _ => false,
                }
        });
        self
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(crate) struct Inventory {
    pub processor: String,
    pub motherboard: String,
    #[serde(deserialize_with = "readings")]
    pub sensors: Vec<Reading>,
    pub warnings: Vec<String>,
    #[serde(rename = "PawnIORegistered")]
    pub pawn_io_registered: Option<bool>,
}

fn readings<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<Reading>, D::Error> {
    Ok(Vec::<Reading>::deserialize(input)?
        .into_iter()
        .map(Reading::validated)
        .collect())
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Selection {
    pub values: Values,
    pub graphics: String,
    pub video_id: String,
    pub board_selection: String,
    pub fan_names: [String; 2],
    pub fan_rpm: [Option<u32>; 2],
    pub sources: BTreeMap<String, String>,
    pub pending: Option<usize>,
    pub needs_choice: [bool; 4],
}

#[derive(Clone, Debug)]
pub(crate) struct Choice {
    pub label: String,
    pub checked: bool,
    pub enabled: bool,
    pub next: Preferences,
}

fn rank(name: &str, labels: &[&str]) -> Option<usize> {
    labels
        .iter()
        .position(|label| name.trim().eq_ignore_ascii_case(label))
}

impl Inventory {
    pub fn add(&mut self, reading: Reading) {
        self.sensors.push(reading.validated());
    }

    fn pick(
        &self,
        kind: &str,
        id: &str,
        device: Option<&str>,
        labels: &[&str],
    ) -> Option<&Reading> {
        let mut candidates = self
            .sensors
            .iter()
            .filter(|r| r.kind == kind && device.is_none_or(|d| r.device == d));
        if !id.is_empty() {
            return candidates.find(|r| r.id == id);
        }
        candidates
            .filter(|r| r.value.is_some())
            .filter_map(|r| Some((rank(&r.name, labels)?, r)))
            .min_by_key(|&(priority, _)| priority)
            .map(|(_, r)| r)
    }

    fn board(&self, saved: &str) -> (Option<&Reading>, &'static str) {
        if !saved.is_empty() {
            let sensor = self.pick("board", saved, None, &[]);
            let status = if sensor.and_then(|r| r.value).is_some() {
                "manual"
            } else {
                "saved-unavailable"
            };
            return (sensor, status);
        }
        // Only a uniquely best named channel is safe. Never infer the board
        // temperature from a numbered channel, its position or the reading.
        let mut available = false;
        let mut best = None;
        let mut priority = usize::MAX;
        for r in self
            .sensors
            .iter()
            .filter(|r| r.kind == "board" && r.value.is_some())
        {
            available = true;
            if let Some(n) = rank(&r.name.replace(['_', '-'], " "), BOARD) {
                if n < priority {
                    best = Some(r);
                    priority = n;
                } else if n == priority {
                    best = None;
                }
            }
        }
        match (best, available) {
            (Some(r), _) => (Some(r), "automatic"),
            (None, true) => (None, "choice-required"),
            _ => (None, "unavailable"),
        }
    }

    fn gpu(&self, saved: &str) -> Option<&Reading> {
        let mut visited = HashSet::new();
        let mut devices = self
            .sensors
            .iter()
            .filter(|r| matches!(r.kind.as_str(), "gpu" | "load") && visited.insert(&r.device));
        if !saved.is_empty() {
            return devices.find(|r| r.device == saved);
        }
        // Retain enumeration order on ties. Both metrics must come from the
        // same device, and only core / edge sensors qualify for automatic use.
        devices.min_by_key(|r| {
            let dev = Some(r.device.as_str());
            (
                self.pick("gpu", "", dev, GPU).is_none(),
                self.pick("load", "", dev, LOAD).is_none(),
                r.device.to_ascii_lowercase().starts_with("/gpu-intel"),
            )
        })
    }

    pub fn needs_nvml(&self, selected: &str) -> bool {
        if !selected.is_empty() {
            return selected.starts_with("nvml/");
        }
        !self.sensors.iter().any(|r| {
            r.kind == "gpu"
                && r.value.is_some()
                && rank(&r.name, GPU).is_some()
                && self.pick("load", "", Some(&r.device), LOAD).is_some()
        })
    }

    fn fans(&self, saved: &str) -> [Option<&Reading>; 2] {
        let fans = self.sensors.iter().filter(|r| r.kind == "fan");
        let valid = fans.clone().filter(|r| r.value.is_some());
        let first = if saved.is_empty() {
            valid
                .clone()
                .min_by_key(|r| rank(&r.name, PRIMARY).unwrap_or(usize::MAX))
        } else {
            fans.into_iter().find(|r| r.id == saved)
        };
        let second = valid
            .filter(|&r| first.is_none_or(|f| !std::ptr::eq(f, r)))
            .min_by_key(|r| rank(&r.name, SECONDARY).unwrap_or(usize::MAX));
        [first, second]
    }

    pub fn select(&self, p: &Preferences, [load, ram, rapl]: [Option<u32>; 3]) -> Selection {
        let mut s = Selection::default();
        s.values[2] = load.filter(|n| *n <= 100);
        s.values[3] = ram.filter(|n| *n <= 100);
        if s.values[2].is_some() {
            s.sources
                .insert("cpuLoadPercent".into(), "Windows/GetSystemTimes".into());
        }
        if s.values[3].is_some() {
            s.sources.insert(
                "memoryLoadPercent".into(),
                "Windows/GlobalMemoryStatusEx".into(),
            );
        }

        let cpu = self.pick("cpu", &p.cpu, None, CPU);
        s.values[0] = s.use_sensor("cpuTempC", cpu);
        // The Windows counter is specific to package zero. Its valid positive
        // milliwatts may already have been truncated to zero whole watts.
        let package_zero = cpu.map_or(p.cpu.is_empty(), |r| r.device.ends_with("/0"));
        if let Some(w) = rapl.filter(|w| package_zero && *w <= 1000) {
            s.values[7] = Some(w);
            s.sources
                .insert("cpuPowerW".into(), "Windows/RAPL_Package0_PKG".into());
        } else if let Some(r) = self.pick("power", "", cpu.map(|r| r.device.as_str()), POWER) {
            s.sources.insert("cpuPowerW".into(), r.id.clone());
            s.values[7] = r.value.map(|w| w.trunc() as u32);
        }
        if let Some(card) = self.gpu(&p.gpu) {
            s.graphics.clone_from(&card.model);
            s.video_id.clone_from(&card.device);
            let dev = Some(card.device.as_str());
            s.values[1] = s.use_sensor("gpuTempC", self.pick("gpu", "", dev, GPU));
            s.values[5] = s.use_sensor("gpuLoadPercent", self.pick("load", "", dev, LOAD));
        }
        let (board, status) = self.board(&p.board);
        s.board_selection = status.into();
        s.values[4] = s.use_sensor("boardTempC", board);
        let fans = self.fans(&p.fan);
        s.fan_names = fans.map(|r| {
            r.map_or_else(
                || "—".into(),
                |r| {
                    r.name
                        .replace("CPU Fan", "CPU")
                        .replace("System Fan", "System")
                        .replace("Chassis Fan", "Chassis")
                        .trim()
                        .to_owned()
                },
            )
        });
        s.fan_rpm = [s.use_sensor("fanA", fans[0]), s.use_sensor("fanB", fans[1])];
        s.values[6] = s.use_sensor("fanRpm", fans.get(p.channel).copied().flatten());

        let available = |kind: &str| {
            self.sensors
                .iter()
                .any(|r| r.kind == kind && r.value.is_some())
        };
        s.needs_choice = [
            (s.values[1].is_none() || s.values[5].is_none())
                && self.sensors.iter().any(|r| {
                    r.kind == "gpu"
                        && r.value.is_some()
                        && r.device != s.video_id
                        && self
                            .sensors
                            .iter()
                            .any(|l| l.kind == "load" && l.value.is_some() && l.device == r.device)
                }),
            s.values[0].is_none() && available("cpu"),
            s.values[4].is_none() && available("board"),
            s.values[6].is_none() && available("fan"),
        ];
        s.pending = [2, 1, 3, 0].into_iter().find(|&k| s.needs_choice[k]);
        s
    }
}

impl Selection {
    fn use_sensor(&mut self, key: &str, sensor: Option<&Reading>) -> Option<u32> {
        let r = sensor?;
        self.sources.insert(key.into(), r.id.clone());
        r.value.map(|value| value.round_ties_even() as u32)
    }
}
