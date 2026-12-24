// SPDX-License-Identifier: MPL-2.0
//! Optional NVIDIA readings. No driver dependency at process startup.

use crate::{
    sensors::{Inventory, Reading},
    windows::SystemLibrary,
};
use std::ffi::c_void;
use std::mem::transmute;
use std::ptr::null_mut;

type Device = *mut c_void;
type Init = unsafe extern "C" fn() -> i32;
type GetDevice = unsafe extern "C" fn(u32, *mut Device) -> i32;
type GetTemperature = unsafe extern "C" fn(Device, i32, *mut u32) -> i32;
type GetUsage = unsafe extern "C" fn(Device, *mut Utilization) -> i32;
type Shutdown = unsafe extern "C" fn() -> i32;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

pub struct Gpu {
    _library: SystemLibrary,
    device: Device,
    get_device: GetDevice,
    get_temperature: GetTemperature,
    get_usage: GetUsage,
    shutdown: Shutdown,
}

impl Gpu {
    pub fn open(index: u32) -> Option<Self> {
        let mut gpu = Self::init()?;
        // SAFETY: one initialized session owns this device handle.
        if unsafe { (gpu.get_device)(index, &mut gpu.device) } != 0 || gpu.device.is_null() {
            return None;
        }
        Some(gpu)
    }

    pub(crate) fn init() -> Option<Self> {
        let library = SystemLibrary::load(c"nvml.dll")?;
        // SAFETY: function types match nvml.h. Resolve all exports before
        // initializing NVML and keep this DLL reference until after shutdown.
        unsafe {
            let init = transmute::<*mut c_void, Init>(library.symbol(c"nvmlInit_v2")?);
            let get_device = transmute::<*mut c_void, GetDevice>(
                library.symbol(c"nvmlDeviceGetHandleByIndex_v2")?,
            );
            let get_temperature = transmute::<*mut c_void, GetTemperature>(
                library.symbol(c"nvmlDeviceGetTemperature")?,
            );
            let get_usage = transmute::<*mut c_void, GetUsage>(
                library.symbol(c"nvmlDeviceGetUtilizationRates")?,
            );
            let shutdown = transmute::<*mut c_void, Shutdown>(library.symbol(c"nvmlShutdown")?);
            if init() != 0 {
                return None;
            }
            Some(Self {
                _library: library,
                device: null_mut(),
                get_device,
                get_temperature,
                get_usage,
                shutdown,
            })
        }
    }

    /// Temperature (°C) and utilization (%) of the same GPU. A driver may
    /// support only one of these queries, so validate each result separately.
    pub fn poll(&self) -> [Option<u32>; 2] {
        self.sample(self.device)
    }

    /// Enumerate each adapter independently. Never use a GPU's ordinal in
    /// another API to pair one vendor's utilization with a different sensor.
    pub(crate) fn inventory(&self, tree: &mut Inventory) {
        type Count = unsafe extern "C" fn(*mut u32) -> i32;
        type Name = unsafe extern "C" fn(Device, *mut u8, u32) -> i32;
        let Some(count) = self._library.symbol(c"nvmlDeviceGetCount_v2") else {
            return;
        };
        let Some(name) = self._library.symbol(c"nvmlDeviceGetName") else {
            return;
        };
        // SAFETY: count and name match nvml.h. Read only from driver-owned
        // handles obtained in this enumeration and keep the library alive.
        unsafe {
            let count = transmute::<*mut c_void, Count>(count);
            let name = transmute::<*mut c_void, Name>(name);
            let mut n = 0;
            if count(&mut n) != 0 {
                return;
            }
            for i in 0..n.min(256) {
                let mut handle = null_mut();
                let mut buf = [0; 128];
                if (self.get_device)(i, &mut handle) != 0
                    || handle.is_null()
                    || name(handle, buf.as_mut_ptr(), buf.len() as u32) != 0
                {
                    continue;
                }
                let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
                let model = String::from_utf8_lossy(&buf[..len]);
                let device = format!("nvml/{i}");
                let [temp, load] = self.sample(handle);
                for (kind, suffix, value) in [("gpu", "temperature", temp), ("load", "load", load)]
                {
                    if let Some(value) = value {
                        tree.add(Reading {
                            kind: kind.into(),
                            id: format!("{device}/{suffix}"),
                            name: "GPU Core".into(),
                            value: Some(f64::from(value)),
                            device: device.clone(),
                            model: model.to_string(),
                        });
                    }
                }
            }
        }
    }

    fn sample(&self, device: Device) -> [Option<u32>; 2] {
        const NVML_TEMPERATURE_GPU: i32 = 0;
        let mut temp = 0;
        let mut usage = Utilization::default();
        // SAFETY: the handle belongs to this live NVML session and the
        // destination buffers match unsigned int and nvmlUtilization_t.
        unsafe {
            let temp_ok = (self.get_temperature)(device, NVML_TEMPERATURE_GPU, &mut temp) == 0;
            let usage_ok = (self.get_usage)(device, &mut usage) == 0;
            [
                (temp_ok && (1..=125).contains(&temp)).then_some(temp),
                (usage_ok && usage.gpu <= 100).then_some(usage.gpu),
            ]
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: each constructed Gpu owns exactly one nvmlInit_v2 reference.
        unsafe { (self.shutdown)() };
    }
}
