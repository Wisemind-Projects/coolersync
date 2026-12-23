// SPDX-License-Identifier: MPL-2.0
//! Optional NVIDIA readings. No driver dependency at process startup.

use crate::windows::SystemLibrary;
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
    get_temperature: GetTemperature,
    get_usage: GetUsage,
    shutdown: Shutdown,
}

impl Gpu {
    pub fn open(index: u32) -> Option<Self> {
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
            let mut gpu = Self {
                _library: library,
                device: null_mut(),
                get_temperature,
                get_usage,
                shutdown,
            };
            // Failure still runs Drop to balance the successful initialization.
            if get_device(index, &mut gpu.device) != 0 || gpu.device.is_null() {
                return None;
            }
            Some(gpu)
        }
    }

    /// Temperature (°C) and utilization (%) of the same GPU. A driver may
    /// support only one of these queries, so validate each result separately.
    pub fn poll(&self) -> [Option<u32>; 2] {
        const NVML_TEMPERATURE_GPU: i32 = 0;
        let mut temp = 0;
        let mut usage = Utilization::default();
        // SAFETY: the handle belongs to this live NVML session and the
        // destination buffers match unsigned int and nvmlUtilization_t.
        unsafe {
            let temp_ok = (self.get_temperature)(self.device, NVML_TEMPERATURE_GPU, &mut temp) == 0;
            let usage_ok = (self.get_usage)(self.device, &mut usage) == 0;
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
