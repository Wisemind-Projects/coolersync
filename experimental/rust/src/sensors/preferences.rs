// SPDX-License-Identifier: MPL-2.0
use super::{registry, Choice, Inventory, Selection};
use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const INTERVALS: [u32; 4] = [1000, 1200, 2000, 3000];
const LAUNCH: [(Option<bool>, &str); 3] = [
    (None, "Installer default"),
    (Some(true), "Enabled"),
    (Some(false), "Disabled"),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(crate) struct Preferences {
    pub gpu: String,
    pub cpu: String,
    pub board: String,
    pub fan: String,
    pub interval: u32,
    pub channel: usize,
    pub auto_send: Option<bool>,
    pub portuguese: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            gpu: String::new(),
            cpu: String::new(),
            board: String::new(),
            fan: String::new(),
            interval: 1200,
            channel: 0,
            auto_send: None,
            portuguese: false,
        }
    }
}

fn interval_label(ms: u32, pt: bool) -> String {
    let text = format!("{} s", ms as f64 / 1000.0);
    if pt {
        text.replace('.', ",")
    } else {
        text
    }
}

impl Preferences {
    fn valid(&self) -> bool {
        INTERVALS.contains(&self.interval) && self.channel < 2
    }

    pub(super) fn decode(text: &str) -> Option<Self> {
        let mut p: Self = serde_json::from_str(text).ok()?;
        if !p.valid() {
            return None;
        }
        // Only the retired provider's identifiers migrate to automatic discovery.
        for field in [&mut p.cpu, &mut p.board, &mut p.fan] {
            if field.starts_with("direct/") {
                field.clear();
            }
        }
        Some(p)
    }

    pub fn load() -> Self {
        registry::read("Options")
            .as_deref()
            .and_then(Self::decode)
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        if !self.valid() {
            return Err("Preferences could not be saved.".into());
        }
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        registry::write("Options", &json).map_err(|e| e.to_string())
    }

    fn saved(&self, k: usize) -> &str {
        match k {
            0 => &self.gpu,
            1 => &self.cpu,
            2 => &self.board,
            3 => &self.fan,
            _ => "",
        }
    }

    fn with_source(&self, k: usize, id: &str) -> Self {
        let mut p = self.clone();
        match k {
            0 => p.gpu = id.into(),
            1 => p.cpu = id.into(),
            2 => p.board = id.into(),
            3 => {
                p.fan = id.into();
                p.channel = 0;
            }
            _ => {}
        }
        p
    }

    pub fn current(&self, k: usize, inv: &Inventory, sel: &Selection) -> String {
        let pt = self.portuguese;
        let saved = self.saved(k);
        let auto = saved.is_empty();
        match k {
            4 => return interval_label(self.interval, pt),
            5 => {
                return LAUNCH
                    .iter()
                    .find(|(v, _)| *v == self.auto_send)
                    .map(|(_, text)| tr(text, pt).to_owned())
                    .unwrap_or_default()
            }
            0..=3 => {}
            _ => return String::new(),
        }
        if sel.needs_choice[k] {
            return tr(
                if auto {
                    "Choose source"
                } else {
                    "Saved source unavailable"
                },
                pt,
            )
            .into();
        }
        let source = if !auto {
            saved
        } else if k == 0 {
            &sel.video_id
        } else {
            let key = ["", "cpuTempC", "boardTempC", "fanA"][k];
            sel.sources.get(key).map_or("", String::as_str)
        };
        let name = if k == 0 {
            inv.sensors
                .iter()
                .find(|r| r.device == source)
                .map_or(sel.graphics.as_str(), |r| &r.model)
        } else {
            inv.sensors
                .iter()
                .find(|r| r.id == source)
                .map_or("", |r| &r.name)
        };
        let name = if name.is_empty() {
            tr("Unavailable", pt)
        } else {
            name
        };
        if auto {
            format!("{}  ·  {name}", tr("Automatic", pt))
        } else {
            name.into()
        }
    }

    pub fn choices(&self, k: usize, inv: &Inventory) -> Vec<Choice> {
        let pt = self.portuguese;
        match k {
            4 => {
                return INTERVALS
                    .into_iter()
                    .map(|interval| Choice {
                        label: interval_label(interval, pt),
                        checked: interval == self.interval,
                        enabled: true,
                        next: Self {
                            interval,
                            ..self.clone()
                        },
                    })
                    .collect()
            }
            5 => {
                return LAUNCH
                    .into_iter()
                    .map(|(auto_send, label)| Choice {
                        label: tr(label, pt).into(),
                        checked: auto_send == self.auto_send,
                        enabled: true,
                        next: Self {
                            auto_send,
                            ..self.clone()
                        },
                    })
                    .collect()
            }
            0..=3 => {}
            _ => return Vec::new(),
        }
        let saved = self.saved(k);
        let mut result = vec![Choice {
            label: tr("Automatic", pt).into(),
            checked: saved.is_empty(),
            enabled: true,
            next: self.with_source(k, ""),
        }];
        let mut keys = HashSet::new();
        for r in &inv.sensors {
            let key = match k {
                0 if matches!(r.kind.as_str(), "gpu" | "load") => &r.device,
                1 if r.kind == "cpu" => &r.id,
                2 if r.kind == "board" => &r.id,
                3 if r.kind == "fan" => &r.id,
                _ => continue,
            };
            if !keys.insert(key) {
                continue;
            }
            let label = if k == 0 {
                format!("{}  ·  {}", r.model, r.device)
            } else {
                let unit = if k == 3 { "RPM" } else { "°C" };
                let value = r
                    .value
                    .map_or_else(|| "—".to_owned(), |v| format!("{} {unit}", v.round()));
                format!("{}  ·  {value}  ·  {}", r.name, r.device)
            };
            result.push(Choice {
                label,
                checked: key == saved,
                enabled: k == 0 || r.value.is_some(),
                next: self.with_source(k, key),
            });
        }
        result
    }
}
