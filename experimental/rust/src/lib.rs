// SPDX-License-Identifier: MPL-2.0
//! Native sensor monitoring and opt-in output to one supported HID display.
#[cfg(not(all(windows, target_arch = "x86_64")))]
compile_error!("CoolerSync requires 64-bit Windows (x86_64).");

#[cfg(not(feature = "standalone"))]
mod compat;
mod d3d;
pub mod dashboard;
mod hid;
mod i18n;
mod nvidia;
mod nvml;
mod pawnio;
mod sensors;
mod shared;
pub mod windows;
mod wmi;

use std::{env, ffi::OsString, path::PathBuf, time::Instant};
use windows::Counters;

pub type Values = [Option<u32>; 8];
pub(crate) struct NativeSample {
    started: Instant,
    values: Values,
    shared: [bool; 8],
}

/// Verify the display profile and conflicts without reserving it or writing.
pub fn inspect_display() -> Result<(), &'static str> {
    hid::inspect()
}

pub const FIELDS: [&str; 8] = [
    "cpuTempC",
    "gpuTempC",
    "cpuLoadPercent",
    "memoryLoadPercent",
    "boardTempC",
    "gpuLoadPercent",
    "fanRpm",
    "cpuPowerW",
];

pub struct Monitor {
    counters: Counters,
    gpu: Option<nvml::Gpu>,
    pawn: pawnio::Sensors,
    status: Option<PathBuf>,
}

impl Monitor {
    pub fn from_args() -> Result<Self, String> {
        Self::from_options(env::args_os().skip(1))
    }

    fn from_options(mut args: impl Iterator<Item = OsString>) -> Result<Self, String> {
        let status = match args.next() {
            None if cfg!(feature = "standalone") => None,
            None => env::var_os("ProgramFiles")
                .map(|root| PathBuf::from(root).join("CoolerSync").join("status.json")),
            Some(arg) if arg == "--native" => None,
            Some(arg) if arg == "--status" => Some(PathBuf::from(
                args.next().ok_or("Missing path to status.json")?,
            )),
            _ => return Err("Expected --native or --status PATH".into()),
        };
        if args.next().is_some() {
            return Err("Expected only one option. Use --native or --status PATH.".into());
        }
        Ok(Self {
            status,
            ..Self::native()
        })
    }
    pub fn native() -> Self {
        Self {
            counters: Counters::new(),
            gpu: nvml::Gpu::open(0),
            pawn: pawnio::Sensors::new(),
            status: None,
        }
    }
    pub fn pawnio_status(&self) -> [String; 2] {
        self.pawn.diagnostics()
    }

    pub fn poll(&mut self) -> (Values, [bool; 8]) {
        let [cpu, ram, watts] = self.counters.poll();
        let [temp, usage] = self.gpu.as_ref().map_or([None; 2], nvml::Gpu::poll);
        let [package, board, fan] = self.pawn.poll();
        let native = [package, temp, cpu, ram, board, usage, fan, watts];
        if native.iter().all(Option::is_some) {
            return (native, [false; 8]);
        }
        let imported = self.status.as_deref().and_then(shared::read);
        combine(native, imported)
    }
}

fn combine(mut values: Values, imported: Option<shared::Imported>) -> (Values, [bool; 8]) {
    let mut shared = [false; 8];
    if let Some(sample) = imported {
        let other = sample.values;
        // RAPL only measures package 0. When importing another socket's
        // temperature, only its verified, shared wattage may accompany it.
        if values[0].is_none() && other[0].is_some() && !sample.cpu_is_package_zero {
            values[7] = None;
        }
        // Never combine a temperature from one GPU with usage from another.
        let gpu_available = values[1].is_some() || values[5].is_some();
        for i in 0..8 {
            if i == 7 && values[0].is_some() && !shared[0] && !sample.cpu_is_package_zero {
                continue;
            }
            if matches!(i, 1 | 5) && gpu_available {
                continue;
            }
            if values[i].is_none() && other[i].is_some() {
                values[i] = other[i];
                shared[i] = true;
            }
        }
    }
    (values, shared)
}

/// Encoding does not authorize transmission. Only the live monitor owns a sender.
pub fn packet(values: Values) -> Option<[u8; 11]> {
    let mut bytes = [0u8; 11];
    for (i, limit) in [255, 255, 100, 100, 255, 100, 65535, 65535]
        .into_iter()
        .enumerate()
    {
        let n = values[i]?;
        if n > limit {
            return None;
        }
        if i < 6 {
            bytes[1 + i] = n as u8;
        } else {
            let offset = 7 + 2 * (i - 6);
            bytes[offset..offset + 2].copy_from_slice(&(n as u16).to_be_bytes());
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorded_csharp_packet_and_invalid_values() {
        let input = [51, 42, 66, 48, 40, 4, 1215, 34].map(Some);
        assert_eq!(
            packet(input),
            Some([0, 0x33, 0x2a, 0x42, 0x30, 0x28, 4, 4, 0xbf, 0, 0x22])
        );
        for i in 0..8 {
            let mut row = input;
            row[i] = None;
            assert!(packet(row).is_none());
            row[i] = Some([256, 256, 101, 101, 256, 101, 65536, 65536][i]);
            assert!(packet(row).is_none());
        }
    }

    #[test]
    fn native_precedence_and_no_gpu_mixing() {
        let native = [
            None,
            Some(43),
            Some(0),
            Some(56),
            None,
            None,
            None,
            Some(32),
        ];
        let (row, flags) = combine(
            native,
            Some(shared::Imported {
                values: [Some(40); 8],
                cpu_is_package_zero: true,
            }),
        );
        assert_eq!(
            row,
            [
                Some(40),
                Some(43),
                Some(0),
                Some(56),
                Some(40),
                None,
                Some(40),
                Some(32)
            ]
        );
        assert_eq!(flags, [true, false, false, false, true, false, true, false]);
        assert_eq!(combine(native, None), (native, [false; 8]));
    }
}
