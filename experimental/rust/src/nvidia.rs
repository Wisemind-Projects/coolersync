// SPDX-License-Identifier: MPL-2.0
//! Selectable NVIDIA sensors, with LibreHardwareMonitor 0.9.6 device and channel IDs.
mod api;

use crate::{
    d3d::Engines,
    sensors::{Inventory, Reading},
};
use api::{Api, Gpu};

const LOADS: [&str; 4] = [
    "GPU Core",
    "GPU Memory Controller",
    "GPU Video Engine",
    "GPU Bus",
];

pub(crate) struct Nvidia {
    adapters: Vec<Adapter>,
    api: Api,
}

struct Adapter {
    gpu: Gpu,
    device: String,
    model: String,
    mask: u32,
    engines: Option<Engines>,
    // Freeze the channel layout at detection. A failed read must not renumber
    // D3D engines or turn one saved source into another.
    temperatures: [Option<u32>; 3],
    loads: [bool; 4],
    powers: [Option<u32>; 4],
}

impl Nvidia {
    pub(crate) fn open() -> Option<Self> {
        let api = Api::open()?;
        let mut adapters = Vec::new();
        for (index, gpu) in api.devices() {
            adapters.push(Adapter {
                gpu,
                device: format!("/gpu-nvidia/{index}"),
                model: api.name(gpu),
                mask: api.thermal_mask(gpu),
                engines: api.luid(gpu).and_then(Engines::open),
                temperatures: api.temperatures(gpu).map(|v| v.map(|(target, _)| target)),
                loads: api.loads(gpu).map(|v| v.is_some()),
                powers: api.powers(gpu).map(|v| v.map(|(domain, _)| domain)),
            });
        }
        (!adapters.is_empty()).then_some(Self { adapters, api })
    }

    pub(crate) fn inventory(&mut self, inv: &mut Inventory) {
        for adapter in &mut self.adapters {
            adapter.inventory(&self.api, inv);
        }
    }
}

fn temperature_name(target: u32) -> &'static str {
    match target {
        1 => "GPU Core",
        2 => "GPU Memory",
        4 => "GPU Power Supply",
        8 => "GPU Board",
        9 => "GPU Visual Computing Board",
        10 => "GPU Visual Computing Inlet",
        11 => "GPU Visual Computing Outlet",
        _ => "GPU",
    }
}

fn extra_temperatures(model: &str, values: &[i32; 32]) -> [Option<f64>; 3] {
    // NVAPI returns fixed-point degrees. The driver changes channel meanings
    // between families. In particular, RTX 50 reports core instead of hot spot.
    let temp = |idx: usize| (values[idx] > 0).then(|| f64::from(values[idx]) / 256.0);
    if model.starts_with("NVIDIA GeForce RTX 50") {
        [temp(1), None, temp(2)]
    } else if model.starts_with("NVIDIA GeForce RTX 40") {
        [None, temp(1), temp(7)]
    } else {
        [None, temp(1), temp(9)]
    }
}

impl Adapter {
    fn inventory(&mut self, api: &Api, inv: &mut Inventory) {
        let device = &self.device;
        let model = &self.model;
        let add = |inv: &mut Inventory, kind: &str, id: usize, name: &str, value| {
            let group = if kind == "gpu" { "temperature" } else { "load" };
            inv.add(Reading {
                kind: kind.into(),
                id: format!("{device}/{group}/{id}"),
                device: device.clone(),
                model: model.clone(),
                name: name.into(),
                value,
            });
        };
        let temps = api.temperatures(self.gpu);
        let [core, hot, memory] = api
            .extra(self.gpu, self.mask)
            .map_or([None; 3], |v| extra_temperatures(model, &v));
        for (i, target) in self.temperatures.iter().copied().enumerate() {
            if let Some(target) = target {
                let value = temps[i].filter(|v| v.0 == target).map(|v| f64::from(v.1));
                let value = if target == 1 { core.or(value) } else { value };
                add(inv, "gpu", i, temperature_name(target), value);
            }
        }
        let loads = api.loads(self.gpu);
        for (i, name) in LOADS.iter().enumerate() {
            if self.loads[i] {
                add(inv, "load", i, name, loads[i].map(f64::from));
            }
        }
        let power_base = self.loads.iter().filter(|v| **v).count();
        let powers = api.powers(self.gpu);
        for (i, domain) in self.powers.iter().copied().enumerate() {
            let name = match domain {
                Some(0) => "GPU Power",
                Some(1) => "GPU Board Power",
                _ => continue,
            };
            let value = powers[i].filter(|v| Some(v.0) == domain).map(|v| v.1);
            add(inv, "load", power_base + i, name, value);
        }
        if let Some(engines) = &mut self.engines {
            let count = power_base + self.powers.iter().flatten().count();
            let first_id = if count > 0 { count + 1 } else { 0 };
            engines.inventory(inv, device, model, first_id);
        }
        let base = self.temperatures.iter().flatten().count();
        if hot.is_some() {
            add(inv, "gpu", base + 1, "GPU Hot Spot", hot);
        }
        if memory.is_some() {
            add(inv, "gpu", base + 2, "GPU Memory Junction", memory);
        }
        // LibreHardwareMonitor gives GPU Bus and GPU Memory the same load ID.
        // Keep both entries, preserving their order and distinct display names.
        if let Some(percent) = api.memory(self.gpu) {
            add(inv, "load", 3, "GPU Memory", Some(percent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_thermal_channels_are_family_specific() {
        let mut values = [0; 32];
        values[1] = 54 * 256 + 160;
        values[2] = 60 * 256;
        values[7] = 65 * 256;
        assert_eq!(
            extra_temperatures("NVIDIA GeForce RTX 3060", &values),
            [None, Some(54.625), None]
        );
        assert_eq!(
            extra_temperatures("NVIDIA GeForce RTX 4080", &values),
            [None, Some(54.625), Some(65.0)]
        );
        assert_eq!(
            extra_temperatures("NVIDIA GeForce RTX 5090", &values),
            [Some(54.625), None, Some(60.0)]
        );
    }
}
