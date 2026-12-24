// SPDX-License-Identifier: MPL-2.0
//! Read-only Windows counters. CPU usage and package power need two samples.

use std::ffi::{c_char, c_void, CStr};
use std::mem::{size_of, transmute};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

type Handle = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn ticks(self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }
}

#[repr(C)]
struct MemoryStatus {
    length: u32,
    load: u32,
    // Remaining MEMORYSTATUSEX fields are seven DWORDLONG byte counts.
    bytes: [u64; 7],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GlobalMemoryStatusEx(memory: *mut MemoryStatus) -> i32;
    fn LoadLibraryExA(name: *const c_char, file: Handle, flags: u32) -> Handle;
    fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *mut c_void;
    fn FreeLibrary(module: Handle) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: isize,
        subkey: *const u16,
        name: *const u16,
        flags: u32,
        kind: *mut u32,
        buffer: *mut c_void,
        bytes: *mut u32,
    ) -> i32;
}

pub(crate) fn machine_string(key: &str, name: &str) -> Option<String> {
    const HKLM: isize = 0x80000002u32 as i32 as isize;
    const REG_SZ_ONLY: u32 = 2;
    let key: Vec<_> = key.encode_utf16().chain([0]).collect();
    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 512];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: Both names are terminated and the byte capacity matches the UTF-16 buffer.
    let code = unsafe {
        RegGetValueW(
            HKLM,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ_ONLY,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if code != 0 || size < 2 {
        return None;
    }
    String::from_utf16(&buf[..size as usize / 2 - 1]).ok()
}

/// Owns one DLL reference. Keep it alive for as long as any export is used.
pub(crate) struct SystemLibrary(Handle);

impl SystemLibrary {
    pub(crate) fn pawn_io() -> Option<Self> {
        // An elevated monitor must not search PATH or the current directory for this DLL.
        let root = machine_string(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion",
            "ProgramFilesDir",
        )?;
        if !std::path::Path::new(&root).is_absolute() {
            return None;
        }
        let path: Vec<_> = format!(r"{root}\PawnIO\PawnIOLib.dll")
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: The absolute path is NUL-terminated. Resolve dependencies only from System32.
        let module = unsafe { LoadLibraryExW(path.as_ptr(), null_mut(), 0x800) };
        (!module.is_null()).then_some(Self(module))
    }
    pub(crate) fn load(name: &CStr) -> Option<Self> {
        const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;
        // SAFETY: callers supply constant NUL-terminated ASCII DLL names.
        let module =
            unsafe { LoadLibraryExA(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if module.is_null() {
            None
        } else {
            Some(Self(module))
        }
    }

    pub(crate) fn symbol(&self, name: &CStr) -> Option<*mut c_void> {
        // SAFETY: the module is live and the export name is NUL-terminated.
        let address = unsafe { GetProcAddress(self.0, name.as_ptr()) };
        (!address.is_null()).then_some(address)
    }
}

impl Drop for SystemLibrary {
    fn drop(&mut self) {
        // SAFETY: load acquired this reference and it is released exactly once.
        unsafe { FreeLibrary(self.0) };
    }
}

struct Times {
    idle: u64,
    total: u64,
}

impl Times {
    fn read() -> Option<Self> {
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        // SAFETY: all three output pointers refer to separate writable FILETIMEs.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return None;
        }
        Some(Self {
            idle: idle.ticks(),
            total: kernel.ticks().checked_add(user.ticks())?,
        })
    }

    fn load_since(&self, previous: &Self) -> Option<u32> {
        // GetSystemTimes includes idle ticks in the kernel count.
        let total = self.total.checked_sub(previous.total)?;
        let idle = self.idle.checked_sub(previous.idle)?;
        if previous.total == 0 || total == 0 || idle > total {
            return None;
        }
        Some((100.0 * (1.0 - idle as f64 / total as f64)).round_ties_even() as u32)
    }
}

fn memory_load() -> Option<u32> {
    let mut memory = MemoryStatus {
        length: size_of::<MemoryStatus>() as u32,
        load: 0,
        bytes: [0; 7],
    };
    // SAFETY: length and layout match the x64 MEMORYSTATUSEX structure.
    let ok = unsafe { GlobalMemoryStatusEx(&mut memory) };
    (ok != 0 && memory.load <= 100).then_some(memory.load)
}

// PDH_FMT_COUNTERVALUE with the double member of its union selected.
#[repr(C)]
#[derive(Default)]
struct Formatted {
    status: u32,
    value: f64,
}

impl Formatted {
    fn watts(&self) -> Option<f64> {
        // Only PDH_CSTATUS_VALID_DATA and PDH_CSTATUS_NEW_DATA contain readings.
        (self.status <= 1 && self.value > 0.0 && self.value <= 1_000_000.0)
            .then_some(self.value / 1000.0)
    }
}

type Open = unsafe extern "system" fn(*const u16, usize, *mut Handle) -> u32;
type Add = unsafe extern "system" fn(Handle, *const u16, usize, *mut Handle) -> u32;
type Collect = unsafe extern "system" fn(Handle) -> u32;
type Format = unsafe extern "system" fn(Handle, u32, *mut u32, *mut Formatted) -> u32;
type Close = unsafe extern "system" fn(Handle) -> u32;

struct Power {
    _library: SystemLibrary,
    query: Handle,
    counter: Handle,
    collect: Collect,
    format: Format,
    close: Close,
    primed: bool,
}

impl Power {
    fn open() -> Option<Self> {
        let library = SystemLibrary::load(c"pdh.dll")?;
        let path: Vec<_> = r"\Energy Meter(RAPL_Package0_PKG)\Power"
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: these signatures match pdh.h. Resolve every export before
        // opening the query, then keep the DLL loaded through PdhCloseQuery.
        unsafe {
            let open = transmute::<Handle, Open>(library.symbol(c"PdhOpenQueryW")?);
            let add = transmute::<Handle, Add>(library.symbol(c"PdhAddEnglishCounterW")?);
            let collect = transmute::<Handle, Collect>(library.symbol(c"PdhCollectQueryData")?);
            let format =
                transmute::<Handle, Format>(library.symbol(c"PdhGetFormattedCounterValue")?);
            let close = transmute::<Handle, Close>(library.symbol(c"PdhCloseQuery")?);
            let mut query = null_mut();
            if open(null(), 0, &mut query) != 0 || query.is_null() {
                return None;
            }
            let mut power = Self {
                _library: library,
                query,
                counter: null_mut(),
                collect,
                format,
                close,
                primed: false,
            };
            if add(query, path.as_ptr(), 0, &mut power.counter) != 0 || power.counter.is_null() {
                return None;
            }
            Some(power)
        }
    }

    fn poll(&mut self, consecutive: bool) -> Option<f64> {
        const PDH_FMT_DOUBLE: u32 = 0x200;
        const PDH_FMT_NOSCALE: u32 = 0x1000;
        const PDH_FMT_NOCAP100: u32 = 0x8000;
        let flags = PDH_FMT_DOUBLE | PDH_FMT_NOSCALE | PDH_FMT_NOCAP100;
        let mut sample = Formatted::default();
        // SAFETY: the query owns the counter. The optional type output can be
        // null, and the value buffer has the requested double layout.
        unsafe {
            let ready = self.primed && consecutive;
            self.primed = (self.collect)(self.query) == 0;
            if !self.primed
                || !ready
                || (self.format)(self.counter, flags, null_mut(), &mut sample) != 0
            {
                return None;
            }
        }
        sample.watts()
    }
}

impl Drop for Power {
    fn drop(&mut self) {
        // SAFETY: the query is owned exclusively and its counters close with it.
        unsafe { (self.close)(self.query) };
    }
}

pub struct Counters {
    power: Option<Power>,
    previous: Option<Times>,
    last_poll: Option<Instant>,
}

impl Default for Counters {
    fn default() -> Self {
        Self::new()
    }
}

impl Counters {
    pub fn new() -> Self {
        Self {
            power: Power::open(),
            previous: None,
            last_poll: None,
        }
    }

    /// CPU percentage, memory percentage and package watts, in that order.
    /// After a long pause, prime a new interval instead of reporting stale data.
    pub fn poll(&mut self) -> [Option<u32>; 3] {
        let (cpu, ram, power) = self.poll_precise();
        [cpu, ram, power.map(|w| w as u32)]
    }

    /// The first successful PDH collection only establishes a time base.
    /// The CPU load counter also needs a second poll for a usable frame.
    pub(crate) fn priming_power(&self) -> bool {
        self.last_poll.is_none() && self.power.is_some()
    }

    pub(crate) fn poll_precise(&mut self) -> (Option<u32>, Option<u32>, Option<f64>) {
        let now = Instant::now();
        let consecutive = self
            .last_poll
            .replace(now)
            .is_some_and(|previous| now.duration_since(previous) <= Duration::from_secs(5));
        let watts = self.power.as_mut().and_then(|p| p.poll(consecutive));
        let memory = memory_load();
        let current = Times::read();
        let load = current
            .as_ref()
            .zip(self.previous.as_ref())
            .filter(|_| consecutive)
            .and_then(|(new, old)| new.load_since(old));
        self.previous = current;
        (load, memory, watts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_delta_handles_rounding_and_resets() {
        let prior = Times {
            idle: 10,
            total: 20,
        };
        let load = |idle, total| Times { idle, total }.load_since(&prior);
        assert_eq!(load(17, 28), Some(12)); // 12.5 rounds to even
        assert_eq!(load(15, 28), Some(38));
        assert_eq!(load(18, 28), Some(0));
        assert_eq!(load(10, 28), Some(100));
        assert_eq!(load(10, 20), None);
        assert_eq!(load(9, 28), None);
        assert_eq!(load(20, 28), None);
        assert_eq!(load(10, 19), None);
    }

    #[test]
    fn power_requires_a_valid_counter_and_milliwatts() {
        let convert = |status, value| Formatted { status, value }.watts();
        assert_eq!(convert(0, 57_212.0), Some(57.212));
        assert_eq!(convert(1, 1_000_000.0), Some(1000.0));
        assert_eq!(convert(1, 999.9), Some(0.9999));
        assert_eq!(convert(2, 57_212.0), None);
        for value in [0.0, -1.0, 1_000_001.0, f64::NAN, f64::INFINITY] {
            assert_eq!(convert(0, value), None);
        }
    }
}
