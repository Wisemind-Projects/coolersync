// SPDX-License-Identifier: MPL-2.0
//! Read-only NVAPI bindings. Public interfaces follow NVIDIA's nvapi.h and
//! nvapi_interface.h. The optional extended temperatures, legacy usage and
//! power layouts follow LibreHardwareMonitor v0.9.6, Interop/NvApi.cs.
use crate::windows::SystemLibrary;
use std::{ffi::c_void, mem::transmute, ptr::null_mut};

type Handle = *mut c_void;
type Query = unsafe extern "C" fn(u32) -> *mut c_void;
type Init = unsafe extern "C" fn() -> i32;
type Enumerate = unsafe extern "C" fn(*mut Handle, *mut u32) -> i32;
type Get<T> = unsafe extern "C" fn(Handle, *mut T) -> i32;
type Thermal = unsafe extern "C" fn(Handle, i32, *mut Settings) -> i32;
const MAX_GPUS: usize = 64;

#[derive(Clone, Copy)]
pub(super) struct Gpu(Handle);

fn version<T>(revision: u32) -> u32 {
    size_of::<T>() as u32 | (revision << 16)
}

#[repr(C)]
struct LogicalInfo {
    version: u32,
    luid: *mut u64,
    count: u32,
    physical: [Handle; MAX_GPUS],
    reserved: [u32; 8],
}

#[repr(C)]
#[derive(Default)]
struct Settings {
    version: u32,
    count: u32,
    // Controller, minimum, maximum, current temperature, target.
    sensors: [[u32; 5]; 3],
}

#[repr(C)]
#[derive(Default)]
struct Extra {
    version: u32,
    mask: u32,
    reserved: [i32; 8],
    temperatures: [i32; 32],
}

#[repr(C)]
struct Utilization<const N: usize> {
    version: u32,
    flags: u32,
    // Present flag, percent, then two reserved words on the legacy interface.
    domains: [[u32; N]; 8],
}

#[repr(C)]
#[derive(Default)]
struct Power {
    version: u32,
    count: u32,
    // Domain, reserved, power in thousandths of a percent, reserved.
    domains: [[u32; 4]; 4],
}

#[repr(C)]
#[derive(Default)]
struct Memory {
    version: u32,
    total: u32,
    available: u32,
    system: u32,
    shared: u32,
    free: u32,
}

pub(super) struct Api {
    _library: SystemLibrary,
    unload: Init,
    enumerate: Enumerate,
    name: Get<u8>,
    logical: Option<Get<Handle>>,
    logical_info: Option<Get<LogicalInfo>>,
    adapter_id: Option<Get<u64>>,
    thermal: Option<Thermal>,
    extended: Option<Get<Extra>>,
    usage: Option<Get<Utilization<2>>>,
    legacy: Option<Get<Utilization<4>>>,
    power: Option<Get<Power>>,
    memory: Option<Get<Memory>>,
}

impl Api {
    pub(super) fn open() -> Option<Self> {
        let library = SystemLibrary::load(c"nvapi64.dll")?;
        // SAFETY: NVAPI uses cdecl. Resolve each interface using its specific
        // prototype. A null result means this driver lacks that interface.
        // The library stays loaded for the full lifetime of the session.
        unsafe {
            let query = transmute::<*mut c_void, Query>(library.symbol(c"nvapi_QueryInterface")?);
            macro_rules! resolve {
                ($id:expr, $ty:ty) => {
                    transmute::<*mut c_void, Option<$ty>>(query($id))
                };
            }
            let init = resolve!(0x0150e828, Init)?;
            let unload = resolve!(0xd22bdd7e, Init)?;
            let enumerate = resolve!(0xe5ac921f, Enumerate)?;
            let name = resolve!(0xceee8e9f, Get<u8>)?;
            if init() != 0 {
                return None;
            }
            Some(Self {
                unload,
                enumerate,
                name,
                logical: resolve!(0xadd604d1, Get<Handle>),
                logical_info: resolve!(0x842b066e, Get<LogicalInfo>),
                adapter_id: resolve!(0x0ff07fde, Get<u64>),
                thermal: resolve!(0xe3640a56, Thermal),
                extended: resolve!(0x65fe3aad, Get<Extra>),
                usage: resolve!(0x60ded2ed, Get<Utilization<2>>),
                legacy: resolve!(0x189a1fdf, Get<Utilization<4>>),
                power: resolve!(0xedcf624e, Get<Power>),
                memory: resolve!(0x07f9b368, Get<Memory>),
                _library: library,
            })
        }
    }

    pub(super) fn devices(&self) -> Vec<(usize, Gpu)> {
        let mut handles = [null_mut(); MAX_GPUS];
        let mut count = 0;
        // SAFETY: EnumPhysicalGPUs expects exactly NVAPI_MAX_PHYSICAL_GPUS slots.
        if unsafe { (self.enumerate)(handles.as_mut_ptr(), &mut count) } != 0 {
            return Vec::new();
        }
        handles
            .into_iter()
            .take(count as usize)
            .enumerate()
            .filter_map(|(i, h)| (!h.is_null()).then_some((i, Gpu(h))))
            .collect()
    }

    pub(super) fn name(&self, gpu: Gpu) -> String {
        let mut buf = [0; 64];
        // SAFETY: NvAPI_ShortString has space for 64 bytes.
        if unsafe { (self.name)(gpu.0, buf.as_mut_ptr()) } != 0 {
            return "NVIDIA".into();
        }
        let bytes = buf.split(|&b| b == 0).next().unwrap_or_default();
        let text = String::from_utf8_lossy(bytes);
        let name = text.trim();
        if name.to_ascii_uppercase().starts_with("NVIDIA") {
            name.into()
        } else {
            format!("NVIDIA {name}")
        }
    }

    pub(super) fn luid(&self, gpu: Gpu) -> Option<u64> {
        let mut id = 0;
        let mut handle = null_mut();
        // SAFETY: The LUID buffer and all logical GPU fields live until the
        // call returns. No other API's GPU ordinal is used for pairing.
        unsafe {
            if let (Some(logical), Some(info)) = (self.logical, self.logical_info) {
                let mut data = LogicalInfo {
                    version: version::<LogicalInfo>(1),
                    luid: &mut id,
                    count: 0,
                    physical: [null_mut(); MAX_GPUS],
                    reserved: [0; 8],
                };
                if logical(gpu.0, &mut handle) == 0
                    && !handle.is_null()
                    && info(handle, &mut data) == 0
                    && id != 0
                {
                    return Some(id);
                }
            }
            // Older drivers expose the same OS LUID directly.
            (self.adapter_id?(gpu.0, &mut id) == 0 && id != 0).then_some(id)
        }
    }

    pub(super) fn temperatures(&self, gpu: Gpu) -> [Option<(u32, u32)>; 3] {
        let mut data = Settings {
            version: version::<Settings>(2),
            count: 3,
            ..Default::default()
        };
        // SAFETY: 15 is NVAPI_THERMAL_TARGET_ALL. The v2 buffer has three slots.
        if !self
            .thermal
            .is_some_and(|read| unsafe { read(gpu.0, 15, &mut data) } == 0)
        {
            return [None; 3];
        }
        std::array::from_fn(|i| {
            (i < data.count as usize).then(|| {
                let [_, _, _, temperature, target] = data.sensors[i];
                (target, temperature)
            })
        })
    }

    pub(super) fn extra(&self, gpu: Gpu, mask: u32) -> Option<[i32; 32]> {
        if mask == 0 {
            return None;
        }
        let mut data = Extra {
            version: version::<Extra>(2),
            mask,
            ..Default::default()
        };
        // SAFETY: The optional query receives a complete v2 sensor buffer.
        (unsafe { self.extended?(gpu.0, &mut data) } == 0).then_some(data.temperatures)
    }

    pub(super) fn thermal_mask(&self, gpu: Gpu) -> u32 {
        // Probe once at discovery, stopping at the driver's first rejected bit.
        let mut mask = 0;
        for bit in 0..32 {
            if self.extra(gpu, 1 << bit).is_none() {
                break;
            }
            mask |= 1 << bit;
        }
        mask
    }

    pub(super) fn loads(&self, gpu: Gpu) -> [Option<u32>; 4] {
        fn read<const N: usize>(
            gpu: Gpu,
            get: Option<Get<Utilization<N>>>,
        ) -> Option<[Option<u32>; 4]> {
            let mut data = Utilization {
                version: version::<Utilization<N>>(1),
                flags: 0,
                domains: [[0; N]; 8],
            };
            // SAFETY: The signature ties the driver layout to the domain stride.
            if unsafe { get?(gpu.0, &mut data) } != 0 {
                return None;
            }
            Some(std::array::from_fn(|i| {
                let entry = data.domains[i];
                (entry[0] & 1 != 0).then_some(entry[1])
            }))
        }
        read(gpu, self.usage)
            .or_else(|| read(gpu, self.legacy))
            .unwrap_or_default()
    }

    pub(super) fn powers(&self, gpu: Gpu) -> [Option<(u32, f64)>; 4] {
        let mut data = Power {
            version: version::<Power>(1),
            ..Default::default()
        };
        // SAFETY: Power topology v1 has at most four domains.
        if !self
            .power
            .is_some_and(|read| unsafe { read(gpu.0, &mut data) } == 0)
        {
            return [None; 4];
        }
        std::array::from_fn(|i| {
            (i < data.count as usize).then(|| {
                let [domain, _, power, _] = data.domains[i];
                (domain, f64::from(power) / 1000.0)
            })
        })
    }

    pub(super) fn memory(&self, gpu: Gpu) -> Option<f64> {
        let mut data = Memory {
            version: version::<Memory>(2),
            ..Default::default()
        };
        // SAFETY: GPU_GetMemoryInfo takes a physical handle and a v2 buffer.
        if unsafe { self.memory?(gpu.0, &mut data) } != 0 || data.total == 0 {
            return None;
        }
        let used = data.total.checked_sub(data.free)?;
        Some(100.0 * f64::from(used) / f64::from(data.total))
    }
}

impl Drop for Api {
    fn drop(&mut self) {
        // SAFETY: Exactly one successful NvAPI_Initialize per Api.
        unsafe { (self.unload)() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_versions_include_the_x64_buffer_size() {
        assert_eq!(version::<LogicalInfo>(1), 0x10238);
        assert_eq!(version::<Settings>(2), 0x20044);
        assert_eq!(version::<Extra>(2), 0x200a8);
        assert_eq!(version::<Utilization<2>>(1), 0x10048);
        assert_eq!(version::<Utilization<4>>(1), 0x10088);
        assert_eq!(version::<Power>(1), 0x10048);
        assert_eq!(version::<Memory>(2), 0x20018);
    }
}
