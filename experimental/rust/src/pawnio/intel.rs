// SPDX-License-Identifier: MPL-2.0
//! Intel Alder Lake desktop thermal sensors and RAPL energy counters.
//! Sensor order and identifiers follow LibreHardwareMonitor v0.9.6
//! (CpuId.cs, CpuGroup.cs and IntelCpu.cs).
use super::{Error, Module, INTEL};
use crate::sensors::{Inventory, Reading};
use std::arch::x86_64::__cpuid;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const TARGET: u64 = 0x1a2;
const CORE_STATUS: u64 = 0x19c;
const PACKAGE_STATUS: u64 = 0x1b1;
const RAPL_UNIT: u64 = 0x606;
// Register and persistent sensor index. LHM omits the graphics domain (2)
// from the CPU on Windows, without renumbering later domains.
const ENERGY: [(u64, usize, &str); 4] = [
    (0x611, 0, "CPU Package"),
    (0x639, 1, "CPU Cores"),
    (0x619, 3, "CPU Memory"),
    (0x64d, 4, "CPU Platform"),
];

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn GetProcessAffinityMask(process: isize, allowed: *mut usize, system: *mut usize) -> i32;
    fn GetCurrentThread() -> isize;
    fn SetThreadAffinityMask(thread: isize, mask: usize) -> usize;
}

fn supported() -> bool {
    let id = __cpuid(0);
    if id.eax < 6 || (id.ebx, id.edx, id.ecx) != (0x756e6547, 0x49656e69, 0x6c65746e) {
        return false;
    }
    let features = __cpuid(1);
    let cpu = features.eax;
    let family = (cpu >> 8) & 0xf;
    let model = ((cpu >> 12) & 0xf0) | ((cpu >> 4) & 0xf);
    family == 6 && model == 0x97 && features.edx & (1 << 5) != 0 && __cpuid(6).eax & (1 << 6) != 0
}

// Synchronous reads only. Restore on both errors and unwinding, and never
// continue sampling after a failed restore.
fn pinned<T>(mask: usize, action: impl FnOnce() -> T) -> Result<T, Error> {
    struct Restore(usize);
    impl Restore {
        fn finish(&mut self) -> Result<(), Error> {
            // SAFETY: The guard stays on the thread that returned this mask.
            if self.0 != 0 && unsafe { SetThreadAffinityMask(GetCurrentThread(), self.0) } == 0 {
                return Err(Error::Invalid);
            }
            self.0 = 0;
            Ok(())
        }
    }
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = self.finish();
        }
    }
    // SAFETY: Current-thread pseudo handle, single logical CPU mask.
    let old = unsafe { SetThreadAffinityMask(GetCurrentThread(), mask) };
    if old == 0 {
        return Err(Error::Unsupported);
    }
    let mut restore = Restore(old);
    let value = action();
    restore.finish()?;
    Ok(value)
}

fn msr(module: &Module, register: u64) -> Result<u64, Error> {
    module.read(c"ioctl_read_msr", &[register])
}

fn target(module: &Module) -> Result<u32, Error> {
    let value = ((msr(module, TARGET)? >> 16) & 0xff) as u32;
    if !(1..=125).contains(&value) {
        return Err(Error::Invalid);
    }
    Ok(value)
}

fn temperature(target: u32, status: u64) -> Result<u32, Error> {
    let distance = ((status >> 16) & 0x7f) as u32;
    if status & (1 << 31) == 0 || !(1..=125).contains(&target) || distance >= target {
        return Err(Error::Invalid);
    }
    Ok(target - distance)
}

struct Core {
    mask: usize,
    target: Option<u32>,
    name: String,
    degrees: Option<u32>,
}

// CPUID.1:EBX[31:24] is the initial APIC ID. Strip the SMT bits
// before sorting so the two logical siblings share a single sensor.
fn core_id(ebx: u32, cache_eax: u32) -> Result<u32, Error> {
    let logical = (ebx >> 16) & 0xff;
    let cores = (cache_eax >> 26) + 1;
    let threads = logical / cores;
    if threads == 0 {
        return Err(Error::Unsupported);
    }
    let id = (ebx >> 24) / threads.next_power_of_two();
    if id >= cores.next_power_of_two() {
        return Err(Error::Unsupported); // A different socket.
    }
    Ok(id)
}

fn discover() -> Result<Vec<Core>, Error> {
    let (mut allowed, mut system) = (0, 0);
    // SAFETY: Both mask outputs are writable, native pointer-sized values.
    let ok = unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut allowed, &mut system) };
    // A restricted process could silently renumber saved per-core IDs.
    if ok == 0 || allowed == 0 || allowed != system || __cpuid(6).eax & 1 == 0 {
        return Err(Error::Unsupported);
    }
    let typed = __cpuid(0).eax >= 0x1a;
    let mut cores = BTreeMap::new();
    while allowed != 0 {
        let mask = 1usize << allowed.trailing_zeros();
        allowed &= allowed - 1;
        let (id, kind) = pinned(mask, || {
            let id = core_id(__cpuid(1).ebx, __cpuid(4).eax);
            let kind = if typed { __cpuid(0x1a).eax >> 24 } else { 0 };
            (id, kind)
        })?;
        cores.entry(id?).or_insert((mask, kind));
    }
    let count = cores.len();
    let (mut performance, mut efficient) = (0, 0);
    Ok(cores
        .into_values()
        .enumerate()
        .map(|(i, (mask, kind))| {
            let name = match kind {
                0x40 => {
                    performance += 1;
                    format!("P-Core #{performance}")
                }
                0x20 => {
                    efficient += 1;
                    format!("E-Core #{efficient}")
                }
                _ if count == 1 => "CPU Core".into(),
                _ => format!("CPU Core #{}", i + 1),
            };
            Core {
                mask,
                name,
                target: None,
                degrees: None,
            }
        })
        .collect())
}

fn watts(
    previous: &mut Option<(Instant, u32)>,
    now: Instant,
    ticks: u32,
    unit: f64,
) -> Option<f64> {
    let sample = (now, ticks);
    let (then, old) = *previous.get_or_insert(sample);
    let elapsed = now.duration_since(then);
    if elapsed < Duration::from_millis(10) {
        return None;
    }
    *previous = Some(sample);
    // After resume the previous counter may have reset or wrapped repeatedly.
    (elapsed <= Duration::from_secs(5))
        .then(|| f64::from(ticks.wrapping_sub(old)) * unit / elapsed.as_secs_f64())
}

struct Catalog {
    cores: Vec<Core>,
    unit: Option<f64>,
    counters: [Option<(Instant, u32)>; ENERGY.len()],
}

impl Catalog {
    fn open(module: Option<&Module>) -> Result<Self, Error> {
        let mut cores = discover()?;
        let mut unit = None;
        if let Some(module) = module {
            for core in &mut cores {
                core.target = Some(pinned(core.mask, || target(module))??);
            }
            let raw = pinned(1, || msr(module, RAPL_UNIT))??;
            unit = Some(1.0 / f64::from(1u32 << ((raw >> 8) & 0x1f)));
        }
        Ok(Self {
            cores,
            unit,
            counters: [None; ENERGY.len()],
        })
    }

    fn report(
        &mut self,
        inv: &mut Inventory,
        package: Option<u32>,
        energy: [Option<u32>; ENERGY.len()],
        now: Instant,
    ) {
        let model = inv.processor.replace("(R)", "").replace("(TM)", "");
        let mut add = |kind: &str, index: usize, name: &str, value| {
            let channel = if kind == "cpu" {
                "temperature"
            } else {
                "power"
            };
            inv.add(Reading {
                kind: kind.into(),
                id: format!("/intelcpu/0/{channel}/{index}"),
                device: "/intelcpu/0".into(),
                model: model.clone(),
                name: name.into(),
                value,
            })
        };
        let mut index = 0;
        if self.cores.len() > 1 {
            let values = self.cores.iter().map(|core| core.degrees);
            let maximum = values.clone().flatten().max();
            // Avoid treating a failed read as a zero-degree measurement.
            let total: Option<u32> = values.sum();
            add("cpu", 0, "Core Max", maximum.map(f64::from));
            add(
                "cpu",
                1,
                "Core Average",
                total.map(|v| f64::from(v) / self.cores.len() as f64),
            );
            index = 2;
        }
        for core in &self.cores {
            add("cpu", index, &core.name, core.degrees.map(f64::from));
            index += 1;
        }
        add("cpu", index, "CPU Package", package.map(f64::from));
        for (i, (_, id, name)) in ENERGY.into_iter().enumerate() {
            let previous = &mut self.counters[i];
            let value = energy[i]
                .zip(self.unit)
                .and_then(|(ticks, unit)| watts(previous, now, ticks, unit));
            // An unsupported register is not a sensor. Keep discovered rows
            // visible while warming up or after an intermittent read error.
            if previous.is_some() || self.unit.is_none() {
                add("power", id, name, value);
            }
        }
    }
}

// Access denied only. Discover the topology once, without opening a PawnIO
// module. Keep the same disabled sources in the menu as the Windows helper.
pub(super) fn unavailable(inv: &mut Inventory) {
    static ROWS: OnceLock<Vec<Reading>> = OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        let mut empty = Inventory {
            processor: inv.processor.clone(),
            ..Default::default()
        };
        if supported() {
            if let Ok(mut catalog) = Catalog::open(None) {
                catalog.report(&mut empty, None, [None; ENERGY.len()], Instant::now());
            }
        }
        empty.sensors
    });
    inv.sensors.extend_from_slice(rows);
}

pub(super) struct Package {
    module: Module,
    target: u32,
    catalog: Option<Catalog>,
}
impl Package {
    pub(super) fn open() -> Result<Self, Error> {
        if !supported() {
            return Err(Error::Unsupported);
        }
        let module = Module::open(INTEL)?;
        let target = pinned(1, || target(&module))??;
        Ok(Self {
            module,
            target,
            catalog: None,
        })
    }
    pub(super) fn poll(&self) -> Result<u32, Error> {
        temperature(
            self.target,
            pinned(1, || msr(&self.module, PACKAGE_STATUS))??,
        )
    }

    pub(super) fn inventory(&mut self, inv: &mut Inventory) -> Result<(), Error> {
        // Leave discovery and the extra reads out of the package-only monitor.
        let module = &self.module;
        let catalog = match &mut self.catalog {
            Some(catalog) => catalog,
            slot @ None => slot.insert(Catalog::open(Some(module))?),
        };
        for core in &mut catalog.cores {
            core.degrees = pinned(core.mask, || msr(module, CORE_STATUS))?
                .and_then(|status| temperature(core.target.ok_or(Error::Invalid)?, status))
                .ok();
        }
        let (package, energy) = pinned(1, || {
            let package = msr(module, PACKAGE_STATUS).and_then(|v| temperature(self.target, v));
            let energy =
                ENERGY.map(|(register, _, _)| msr(module, register).ok().map(|v| v as u32));
            (package, energy)
        })?;
        catalog.report(inv, package.ok(), energy, Instant::now());
        package.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_temperature_checks_validity_target_and_delta() {
        let status = 0x80000000 | (58 << 16);
        assert_eq!(temperature(100, status), Ok(42));
        assert_eq!(temperature(95, status), Ok(37));
        assert_eq!(temperature(0, status), Err(Error::Invalid));
        assert_eq!(temperature(100, 58 << 16), Err(Error::Invalid));
        assert_eq!(temperature(50, status), Err(Error::Invalid));
        assert_eq!(temperature(100, 0x80000000), Ok(100));
    }

    #[test]
    fn smt_siblings_share_a_channel_and_other_sockets_are_rejected() {
        // Six cores, two logical processors each.
        let core = |apic: u32| core_id((apic << 24) | (12 << 16), 5 << 26);
        assert_eq!(core(0), Ok(0));
        assert_eq!(core(1), Ok(0));
        assert_eq!(core(10), Ok(5));
        assert_eq!(core(11), Ok(5));
        assert_eq!(core(16), Err(Error::Unsupported));
        assert_eq!(core_id(0, 0), Err(Error::Unsupported));
    }

    #[test]
    fn rapl_primes_wraps_and_restarts_after_a_long_pause() {
        let t = Instant::now();
        let mut previous = None;
        let mut sample =
            |ms, ticks| watts(&mut previous, t + Duration::from_millis(ms), ticks, 0.5);
        assert_eq!(sample(0, u32::MAX - 1), None);
        assert_eq!(sample(2, u32::MAX), None);
        assert_eq!(sample(500, 2), Some(4.0));
        assert_eq!(sample(9000, 80), None);
        assert_eq!(sample(10000, 90), Some(5.0));
    }

    #[test]
    fn six_core_inventory_keeps_ids_with_or_without_access() {
        let mut catalog = Catalog {
            cores: (0..6)
                .map(|i| Core {
                    mask: 1 << (i * 2),
                    target: None,
                    name: format!("CPU Core #{}", i + 1),
                    degrees: None,
                })
                .collect(),
            unit: None,
            counters: [None; ENERGY.len()],
        };
        let mut inv = Inventory {
            processor: "12th Gen Intel(R) Core(TM) i5-12400F".into(),
            ..Default::default()
        };
        let t = Instant::now();
        catalog.report(&mut inv, None, [None; 4], t);
        let disabled = std::mem::take(&mut inv.sensors);
        assert_eq!(disabled.len(), 13);
        assert!(disabled.iter().all(|r| r.value.is_none()));
        for (core, degrees) in catalog.cores.iter_mut().zip([39, 37, 38, 41, 34, 33]) {
            core.degrees = Some(degrees);
        }
        catalog.unit = Some(0.5);
        catalog.report(&mut inv, Some(41), [Some(0); 4], t);
        assert!(inv.sensors[9..].iter().all(|r| r.value.is_none()));
        inv.sensors.clear();
        catalog.report(
            &mut inv,
            Some(41),
            [46, 42, 0, 0].map(Some),
            t + Duration::from_secs(1),
        );
        let rows = &inv.sensors;
        assert_eq!(rows.len(), 13);
        for (active, unavailable) in rows.iter().zip(disabled) {
            assert_eq!(active.device, "/intelcpu/0");
            assert_eq!(active.model, "12th Gen Intel Core i5-12400F");
            assert_eq!(active.id, unavailable.id);
            assert_eq!(active.name, unavailable.name);
        }
        assert_eq!(rows[0].value, Some(41.0));
        assert_eq!(rows[1].value, Some(37.0));
        assert_eq!(rows[7].name, "CPU Core #6");
        assert_eq!(rows[8].id, "/intelcpu/0/temperature/8");
        assert_eq!(rows[9].value, Some(23.0));
        assert_eq!(rows[10].value, Some(21.0));
        assert_eq!(rows[11].id, "/intelcpu/0/power/3");
        assert_eq!(rows[12].id, "/intelcpu/0/power/4");
        assert!(rows[11..].iter().all(|r| r.value.is_none()));
    }
}
