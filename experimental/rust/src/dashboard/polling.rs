// SPDX-License-Identifier: MPL-2.0
//! One worker owns all the sensor handles for their full lifetime. Only
//! snapshots may cross the thread boundary, never a live DLL or I/O handle.
#[cfg(not(feature = "standalone"))]
use crate::compat::Bridge;
use crate::{
    hid::DisplayInfo,
    nvidia::Nvidia,
    nvml::Gpu,
    packet, pawnio,
    sensors::{Inventory, Preferences, Selection},
    shared,
    windows::{machine_string, Counters},
    NativeSample, FIELDS,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use time::OffsetDateTime;

#[derive(Default, Clone, Debug, PartialEq)]
pub(super) enum Mode {
    #[cfg(not(feature = "standalone"))]
    #[default]
    Compatible,
    #[cfg_attr(feature = "standalone", default)]
    Native,
    Preview(PathBuf),
}

impl Mode {
    pub(super) fn compatible() -> Result<Self, String> {
        #[cfg(not(feature = "standalone"))]
        {
            Ok(Self::Compatible)
        }
        #[cfg(feature = "standalone")]
        {
            Err("The standalone edition has no .NET sensor provider.".into())
        }
    }
}
enum Provider {
    #[cfg(not(feature = "standalone"))]
    Library(Result<Bridge, String>),
    Native(Box<Native>),
    Preview(PathBuf),
}

pub(super) struct Poller {
    provider: Provider,
    counters: Counters,
    gpu: Option<Gpu>,
}

pub(super) struct Snapshot {
    pub time: OffsetDateTime,
    pub sample: NativeSample,
    pub inv: Inventory,
    pub sel: Selection,
    pub watts: Option<f64>,
    pub display: DisplayInfo,
    pub preview: bool,
    pub failure: bool,
}

impl Snapshot {
    pub fn fresh(&self) -> bool {
        Instant::now()
            .checked_duration_since(self.sample.started)
            .is_some_and(|age| age <= Duration::from_secs(5))
    }
    pub fn ready(&self) -> bool {
        !self.preview
            && !self.failure
            && !self.sample.shared.contains(&true)
            && self.fresh()
            && self.display.compatible()
            && packet(self.sample.values).is_some()
    }
}

struct Native {
    pawn: pawnio::Sensors,
    nvidia: Option<Nvidia>,
    metadata: Inventory,
}
impl Native {
    fn open() -> Self {
        let metadata = Inventory {
            processor: machine_string(
                r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "ProcessorNameString",
            )
            .unwrap_or_default()
            .trim()
            .to_owned(),
            motherboard: machine_string(r"HARDWARE\DESCRIPTION\System\BIOS", "BaseBoardProduct")
                .unwrap_or_default(),
            pawn_io_registered: Some(
                machine_string(r"SYSTEM\CurrentControlSet\Services\PawnIO", "DisplayName")
                    .is_some(),
            ),
            ..Default::default()
        };
        Self {
            pawn: pawnio::Sensors::new(),
            nvidia: Nvidia::open(),
            metadata,
        }
    }

    fn inventory(&mut self) -> Inventory {
        let mut inv = self.metadata.clone();
        self.pawn.inventory(&mut inv);
        if let Some(gpu) = &mut self.nvidia {
            gpu.inventory(&mut inv);
        }
        inv
    }
}

impl Poller {
    pub fn new(mode: Mode) -> Self {
        let provider = match mode {
            Mode::Native => Provider::Native(Box::new(Native::open())),
            #[cfg(not(feature = "standalone"))]
            Mode::Compatible => Provider::Library(Bridge::open()),
            Mode::Preview(path) => Provider::Preview(path),
        };
        Self {
            provider,
            counters: Counters::new(),
            gpu: None,
        }
    }

    pub fn poll(&mut self, p: &Preferences) -> Snapshot {
        let started = Instant::now();
        let time = OffsetDateTime::now_utc();
        let priming = self.counters.priming_power();
        let (mut load, mut memory, mut power) = self.counters.poll_precise();
        let mut preview = false;
        #[cfg(not(feature = "standalone"))]
        let mut failure = false;
        #[cfg(feature = "standalone")]
        let failure = false;
        let mut inv = match &mut self.provider {
            #[cfg(not(feature = "standalone"))]
            Provider::Library(bridge) => {
                let result = bridge
                    .as_mut()
                    .map_err(|e| e.clone())
                    .and_then(|b| b.poll(power.is_none()));
                match result {
                    Ok((tree, fallback)) => {
                        power = power.or(fallback);
                        tree
                    }
                    Err(message) => {
                        failure = true;
                        *bridge = Err(message.clone());
                        Inventory {
                            warnings: vec![message],
                            ..Default::default()
                        }
                    }
                }
            }
            Provider::Native(native) => {
                // Avoid loading WMI just to fill an incomplete warm-up frame.
                if !priming {
                    power = power.or_else(crate::wmi::package_watts);
                }
                native.inventory()
            }
            Provider::Preview(path) => {
                // Never promote a file to a live source, even with a full inventory.
                preview = true;
                let (values, tree) = shared::read_tree(path)
                    .map(|(sample, mut root)| (sample.values, root["sample"]["Hardware"].take()))
                    .unwrap_or_default();
                load = values[2];
                memory = values[3];
                power = if tree["Sources"]["cpuPowerW"] == "Windows/RAPL_Package0_PKG" {
                    values[7].map(f64::from)
                } else {
                    None
                };
                serde_json::from_value(tree).unwrap_or_default()
            }
        };
        if !preview && inv.needs_nvml(&p.gpu) {
            if self.gpu.is_none() {
                self.gpu = Gpu::init();
            }
            if let Some(gpu) = &self.gpu {
                gpu.inventory(&mut inv);
            } else if !p.gpu.is_empty() {
                inv.warnings.push("NVML unavailable.".into());
            }
        }
        let sel = inv.select(p, [load, memory, power.map(|n| n as u32)]);
        let watts = sel.sources.get("cpuPowerW").and_then(|id| {
            if id == "Windows/RAPL_Package0_PKG" {
                power
            } else {
                inv.sensors
                    .iter()
                    .find(|r| r.id == *id && r.kind == "power")?
                    .value
            }
        });
        let sample = NativeSample {
            started,
            values: sel.values,
            shared: [preview; 8],
        };
        let display = DisplayInfo::detect();
        Snapshot {
            time,
            sample,
            inv,
            sel,
            watts,
            display,
            preview,
            failure,
        }
    }
}

/// Exercise the actual library, private pipe, Windows counters and Rust
/// selection together. No device reservation, writes or preferences.
pub fn probe_compat() -> Result<(), String> {
    let mut source = Poller::new(Mode::compatible()?);
    let p = Preferences::default();
    let first = source.poll(&p);
    if first.failure {
        return Err(first.inv.warnings.join(", "));
    }
    std::thread::sleep(Duration::from_millis(1050));
    let s = source.poll(&p);
    if s.failure {
        return Err(s.inv.warnings.join(", "));
    }
    let missing: Vec<_> = FIELDS
        .into_iter()
        .zip(s.sel.values)
        .filter_map(|(k, v)| v.is_none().then_some(k))
        .collect();
    println!(
        "{}",
        serde_json::json!({"provider":"LibreHardwareMonitor","sensorCount":s.inv.sensors.len(),
   "missing":missing,"warnings":s.inv.warnings,"display":s.display.state,"board":s.sel.board_selection,
   "validPacket":s.fresh()&&packet(s.sample.values).is_some()})
    );
    Ok(())
}

/// Fixed read-only sequence for Compare-Providers.ps1. Two priming polls
/// precede the nine snapshots (one reference point, eight timed intervals).
/// No persistent preferences or shared readings are used in this path.
pub fn measure_provider(native: bool) -> Result<(), String> {
    use std::io::{self, Write};
    let mode = if native {
        Mode::Native
    } else {
        Mode::compatible()?
    };
    let mut source = Poller::new(mode);
    let p = Preferences::default();
    for i in 0..11 {
        let start = Instant::now();
        let s = source.poll(&p);
        let elapsed = start.elapsed();
        if s.failure || s.preview || s.sample.shared.contains(&true) {
            return Err("Invalid sensor provider".into());
        }
        if i >= 2 {
            let row = serde_json::json!({
                "index":i-2,"us":elapsed.as_micros(),"fresh":s.fresh(),
                "coverage":s.sel.values.iter().flatten().count(),"valid":packet(s.sample.values).is_some(),
                "sources":s.sel.sources,"fans":s.sel.fan_names,"board":s.sel.board_selection,
                "rows":s.inv.sensors,"warnings":s.inv.warnings
            });
            println!("{row}");
            io::stdout().flush().map_err(|e| e.to_string())?;
        }
        std::thread::sleep(Duration::from_secs(1).saturating_sub(start.elapsed()));
    }
    Ok(())
}
