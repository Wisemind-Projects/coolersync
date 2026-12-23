// SPDX-License-Identifier: MPL-2.0
//! Intel Alder Lake desktop package digital thermal sensor.
use super::{Error, Module, INTEL};
use std::arch::x86_64::__cpuid;

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThread() -> isize;
    fn SetThreadAffinityMask(thread: isize, mask: usize) -> usize;
}

fn supported() -> bool {
    let id = __cpuid(0);
    if id.eax < 6 || (id.ebx, id.edx, id.ecx) != (0x756e6547, 0x49656e69, 0x6c65746e) {
        return false;
    }
    let cpu = __cpuid(1).eax;
    let family = (cpu >> 8) & 0xf;
    let model = ((cpu >> 12) & 0xf0) | ((cpu >> 4) & 0xf);
    family == 6 && model == 0x97 && __cpuid(6).eax & (1 << 6) != 0
}

// Pin only for the synchronous MSR read. Both registers must describe
// the same package as the package 0 energy counter.
fn read(module: &Module, register: u64) -> Result<u64, Error> {
    // SAFETY: The current-thread pseudo handle is valid on this thread.
    let thread = unsafe { GetCurrentThread() };
    let old = unsafe { SetThreadAffinityMask(thread, 1) };
    if old == 0 {
        return Err(Error::Unsupported);
    }
    let value = module.read(c"ioctl_read_msr", &[register]);
    // SAFETY: Restore the exact mask returned for this thread, even on failure.
    if unsafe { SetThreadAffinityMask(thread, old) } == 0 {
        return Err(Error::Invalid);
    }
    value
}

fn temperature(target: u32, status: u64) -> Result<u32, Error> {
    let distance = ((status >> 16) & 0x7f) as u32;
    if status & (1 << 31) == 0 || !(1..=125).contains(&target) || distance >= target {
        return Err(Error::Invalid);
    }
    Ok(target - distance)
}

pub(super) struct Package {
    module: Module,
    target: u32,
}
impl Package {
    pub(super) fn open() -> Result<Self, Error> {
        if !supported() {
            return Err(Error::Unsupported);
        }
        let module = Module::open(INTEL)?;
        let target = ((read(&module, 0x1a2)? >> 16) & 0xff) as u32;
        if !(1..=125).contains(&target) {
            return Err(Error::Invalid);
        }
        Ok(Self { module, target })
    }
    pub(super) fn poll(&self) -> Result<u32, Error> {
        temperature(self.target, read(&self.module, 0x1b1)?)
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
}
