// SPDX-License-Identifier: MPL-2.0
//! NCT6687D on MS-7D46 only. Register map and ISA arbitration follow
//! LibreHardwareMonitor v0.9.6 (LpcIO.cs, Nct677X.cs and SuperIOHardware.cs).
//! Writes are limited to addressing and releasing selectors. Never initialize
//! the controller, change a monitor register, or take over a busy EC page.

use super::{Error, Module};
use crate::sensors::{Inventory, Reading};
use std::ffi::{c_char, c_void, CStr};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::{thread, time::Duration};

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexExA(
        attrs: *mut c_void,
        name: *const c_char,
        flags: u32,
        access: u32,
    ) -> RawHandle;
    fn WaitForSingleObject(handle: RawHandle, timeout: u32) -> u32;
    fn ReleaseMutex(handle: RawHandle) -> i32;
    fn GetLastError() -> u32;
}

fn isa_mutex() -> Result<OwnedHandle, Error> {
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const MUTEX_MODIFY_STATE: u32 = 1;
    // SAFETY: the name is NUL-terminated, the default security descriptor is
    // requested, and the only non-null result is transferred to OwnedHandle.
    unsafe {
        let handle = CreateMutexExA(
            std::ptr::null_mut(),
            c"Global\\Access_ISABUS.HTP.Method".as_ptr(),
            0,
            SYNCHRONIZE | MUTEX_MODIFY_STATE,
        );
        if handle.is_null() {
            return Err(Error::Os(GetLastError()));
        }
        Ok(OwnedHandle::from_raw_handle(handle))
    }
}

fn with_isa<T>(mutex: &OwnedHandle, action: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    struct Guard<'a>(&'a OwnedHandle);
    impl Drop for Guard<'_> {
        fn drop(&mut self) {
            // SAFETY: this scope owns the mutex on the current thread.
            unsafe { ReleaseMutex(self.0.as_raw_handle()) };
        }
    }
    // SAFETY: the borrow keeps the handle live until after release.
    let result = unsafe { WaitForSingleObject(mutex.as_raw_handle(), 10) };
    match result {
        0 | 0x80 => {
            let _guard = Guard(mutex);
            // WAIT_ABANDONED also grants ownership, but the bus may be dirty.
            if result == 0x80 {
                return Err(Error::Busy);
            }
            action()
        }
        0x102 => Err(Error::Busy),
        // SAFETY: WAIT_FAILED sets this thread's last error.
        _ => Err(Error::Os(unsafe { GetLastError() })),
    }
}

// Private test seam. Only the operations below are used in production.
trait Lpc {
    fn call(&self, name: &'static CStr, args: &[u64]) -> Result<(), Error>;
    fn read(&self, name: &'static CStr, args: &[u64]) -> Result<u64, Error>;
}

impl Lpc for Module {
    fn call(&self, name: &'static CStr, args: &[u64]) -> Result<(), Error> {
        Module::call(self, name, args)
    }
    fn read(&self, name: &'static CStr, args: &[u64]) -> Result<u64, Error> {
        Module::read(self, name, args)
    }
}

// Configuration mode and page access both require an explicit exit even
// when an intermediate operation fails. Report release failures to the caller.
fn selected<T>(
    io: &dyn Lpc,
    port: u64,
    select: u64,
    release: u64,
    operation: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    struct Selector<'a> {
        io: &'a dyn Lpc,
        port: u64,
        release: u64,
        armed: bool,
    }
    impl Selector<'_> {
        fn finish(&mut self) -> Result<(), Error> {
            self.armed = false;
            self.io.call(c"ioctl_pio_outb", &[self.port, self.release])
        }
    }
    impl Drop for Selector<'_> {
        fn drop(&mut self) {
            if self.armed {
                let _ = self.finish();
            }
        }
    }
    io.call(c"ioctl_pio_outb", &[port, select])?;
    let mut guard = Selector {
        io,
        port,
        release,
        armed: true,
    };
    let value = operation();
    guard.finish()?;
    value
}

fn detect(io: &dyn Lpc) -> Result<u64, Error> {
    for (slot, port) in [(0, 0x2e), (1, 0x4e)] {
        // Selecting a slot clears this module handle's BAR allowlist.
        io.call(c"ioctl_select_slot", &[slot])?;
        let base = selected(io, port, 0x87, 0xaa, || {
            io.call(c"ioctl_pio_outb", &[port, 0x87])?;
            match io.read(c"ioctl_superio_inw", &[0x20])? {
                0xd592 => (),
                0x0000 | 0xffff => return Ok(None),
                _ => return Err(Error::Unsupported),
            }
            // The official module enumerates LDNs while finding BARs.
            // Re-select the hardware monitor afterwards and verify it is live.
            io.call(c"ioctl_find_bars", &[])?;
            io.call(c"ioctl_superio_outb", &[7, 0x0b])?;
            if io.read(c"ioctl_superio_inb", &[7])? != 0x0b {
                return Err(Error::Invalid);
            }
            let enabled = io.read(c"ioctl_superio_inb", &[0x30])?;
            if enabled >= 0xff || enabled & 1 == 0 {
                return Err(Error::Unsupported);
            }
            let base = io.read(c"ioctl_superio_inw", &[0x60])?;
            thread::sleep(Duration::from_millis(1));
            if io.read(c"ioctl_superio_inw", &[0x60])? != base
                || !(0x100..=0xff8).contains(&base)
                || base & 7 != 0
                || base == 0xcf8
            {
                return Err(Error::Invalid);
            }
            Ok(Some(base))
        })?;
        if let Some(base) = base {
            // Require firmware to have enabled monitoring already.
            let status = page_byte(io, base, 0x80)?;
            if status == 0xff || status & 0x80 == 0 {
                return Err(Error::Unsupported);
            }
            return Ok(base);
        }
    }
    Err(Error::Unsupported)
}

fn page_byte(io: &dyn Lpc, base: u64, index: u8) -> Result<u8, Error> {
    let page = base + 4;
    if io.read(c"ioctl_pio_inb", &[page])? != 0xff {
        thread::sleep(Duration::from_millis(1));
        if io.read(c"ioctl_pio_inb", &[page])? != 0xff {
            return Err(Error::Busy);
        }
    }
    // All supported registers are on page 1. Never write to base+6.
    selected(io, page, 1, 0xff, || {
        io.call(c"ioctl_pio_outb", &[base + 5, u64::from(index)])?;
        let data = io.read(c"ioctl_pio_inb", &[base + 6])?;
        u8::try_from(data).map_err(|_| Error::Invalid)
    })
}

fn temperature(io: &dyn Lpc, base: u64, channel: u8) -> Result<f64, Error> {
    let offset = channel * 2;
    let degrees = page_byte(io, base, offset)? as i8;
    let half = page_byte(io, base, offset + 1)? >> 7;
    Ok(f64::from(degrees) + 0.5 * f64::from(half))
}

fn fan_rpm(io: &dyn Lpc, base: u64, channel: u8) -> Result<u16, Error> {
    // These eight channels report direct big-endian RPM.
    let offset = 0x40 + channel * 2;
    let high = page_byte(io, base, offset)?;
    let low = page_byte(io, base, offset + 1)?;
    Ok(u16::from_be_bytes([high, low]))
}

type Readings = (Option<u32>, Option<u32>);

fn readings(io: &dyn Lpc, base: u64) -> Result<Readings, Error> {
    let temp = temperature(io, base, 1)?; // System
    let rpm = u32::from(fan_rpm(io, base, 4)?); // System Fan #3
    Ok((
        (temp >= 1.0).then_some(temp.round_ties_even() as u32),
        (1..30_000).contains(&rpm).then_some(rpm),
    ))
}

// The indices are part of the saved sensor IDs, including unused headers.
const TEMPERATURES: [&str; 7] = [
    "CPU",
    "System",
    "VRM MOS",
    "PCH",
    "CPU Socket",
    "PCIe x1",
    "M2 #1",
];
const FANS: [&str; 8] = [
    "CPU Fan",
    "Pump Fan",
    "System Fan #1",
    "System Fan #2",
    "System Fan #3",
    "System Fan #4",
    "System Fan #5",
    "System Fan #6",
];

#[derive(Default)]
struct Channels {
    temperatures: [Option<f64>; TEMPERATURES.len()],
    fans: [Option<f64>; FANS.len()],
}

impl Channels {
    fn read(io: &dyn Lpc, base: u64) -> Result<Self, Error> {
        let mut sample = Self::default();
        for (index, value) in sample.temperatures.iter_mut().enumerate() {
            *value = Some(temperature(io, base, index as u8)?);
        }
        for (index, value) in sample.fans.iter_mut().enumerate() {
            *value = Some(f64::from(fan_rpm(io, base, index as u8)?));
        }
        Ok(sample)
    }

    fn append(inv: &mut Inventory, sample: Result<Self, Error>) -> Result<(), Error> {
        const DEVICE: &str = "/lpc/nct6687d/0";
        // Keep the detected channels on a bus error, without partial or stale data.
        let empty = Self::default();
        let channels = sample.as_ref().unwrap_or(&empty);
        for (kind, path, names, values) in [
            (
                "board",
                "temperature",
                &TEMPERATURES[..],
                &channels.temperatures[..],
            ),
            ("fan", "fan", &FANS[..], &channels.fans[..]),
        ] {
            for (index, &name) in names.iter().enumerate() {
                inv.add(Reading {
                    kind: kind.into(),
                    id: format!("{DEVICE}/{path}/{index}"),
                    name: name.into(),
                    value: values[index],
                    device: DEVICE.into(),
                    model: "Nuvoton NCT6687D".into(),
                });
            }
        }
        sample.map(|_| ())
    }
}

pub(super) struct Board {
    mutex: OwnedHandle,
    io: Module,
    base: u64,
}

impl Board {
    pub(super) fn open(module: Module) -> Result<Self, Error> {
        let mutex = isa_mutex()?;
        let base = with_isa(&mutex, || detect(&module))?;
        Ok(Self {
            mutex,
            io: module,
            base,
        })
    }

    pub(super) fn poll(&self) -> Result<Readings, Error> {
        with_isa(&self.mutex, || readings(&self.io, self.base))
    }

    pub(super) fn inventory(&self, inv: &mut Inventory) -> Result<(), Error> {
        let sample = with_isa(&self.mutex, || Channels::read(&self.io, self.base));
        Channels::append(inv, sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    struct Fake {
        responses: RefCell<VecDeque<u64>>,
        calls: RefCell<Vec<(&'static CStr, Vec<u64>)>>,
    }

    impl Fake {
        fn new(responses: &[u64]) -> Self {
            Self {
                responses: RefCell::new(responses.iter().copied().collect()),
                calls: RefCell::new(Vec::new()),
            }
        }

        fn assert_page_reads(&self, offsets: impl IntoIterator<Item = u64>) {
            let calls = self.calls.borrow();
            let mut chunks = calls.chunks(5);
            for offset in offsets {
                let chunk = chunks.next().unwrap();
                assert_eq!(chunk[0], (c"ioctl_pio_inb", vec![0x294]));
                assert_eq!(chunk[1], (c"ioctl_pio_outb", vec![0x294, 1]));
                assert_eq!(chunk[2], (c"ioctl_pio_outb", vec![0x295, offset]));
                assert_eq!(chunk[3], (c"ioctl_pio_inb", vec![0x296]));
                assert_eq!(chunk[4], (c"ioctl_pio_outb", vec![0x294, 0xff]));
            }
            assert!(chunks.next().is_none());
        }
    }

    impl Lpc for Fake {
        fn call(&self, name: &'static CStr, args: &[u64]) -> Result<(), Error> {
            self.calls.borrow_mut().push((name, args.to_vec()));
            Ok(())
        }
        fn read(&self, name: &'static CStr, args: &[u64]) -> Result<u64, Error> {
            self.call(name, args)?;
            self.responses
                .borrow_mut()
                .pop_front()
                .ok_or(Error::Invalid)
        }
    }

    #[test]
    fn only_monitor_ldn_and_matching_chip_can_select_a_page() {
        let io = Fake::new(&[0xffff, 0xd592, 0x0b, 1, 0x290, 0x290, 0xff, 0x80]);
        assert!(matches!(detect(&io), Ok(0x290)));
        let calls = io.calls.borrow();
        assert_eq!(calls[4], (c"ioctl_pio_outb", vec![0x2e, 0xaa]));
        assert_eq!(calls[5], (c"ioctl_select_slot", vec![1]));
        assert_eq!(calls[9], (c"ioctl_find_bars", vec![]));
        assert_eq!(calls[10], (c"ioctl_superio_outb", vec![7, 0x0b]));
        assert_eq!(calls[15], (c"ioctl_pio_outb", vec![0x4e, 0xaa]));
        assert_eq!(calls[18], (c"ioctl_pio_outb", vec![0x295, 0x80]));
        assert_eq!(calls[20], (c"ioctl_pio_outb", vec![0x294, 0xff]));
    }

    #[test]
    fn detection_errors_still_exit_configuration_mode() {
        for replies in [
            &[0xd590][..],
            &[0xd592, 0x0b, 0],
            &[0xd592, 0x0b, 1, 0x290, 0x298],
            &[0xd592, 0x0b, 1, 0x291, 0x291],
            &[0xd592, 0x0b, 1, 0xcf8, 0xcf8],
        ] {
            let io = Fake::new(replies);
            assert!(detect(&io).is_err());
            let calls = io.calls.borrow();
            assert_eq!(calls.last(), Some(&(c"ioctl_pio_outb", vec![0x2e, 0xaa])));
            assert!(!calls.iter().any(|(name, _)| *name == c"ioctl_pio_inb"));
        }
    }

    #[test]
    fn read_exact_channels_and_release_after_every_byte() {
        let io = Fake::new(&[0xff, 42, 0xff, 0x80, 0xff, 4, 0xff, 0xbf]);
        assert!(matches!(readings(&io, 0x290), Ok((Some(42), Some(1215)))));
        io.assert_page_reads([2, 3, 0x48, 0x49]);
        let io = Fake::new(&[0xff, 0xff, 0xff, 0, 0xff, 0xff, 0xff, 0xf8]);
        assert!(matches!(readings(&io, 0x290), Ok((None, None))));
    }

    #[test]
    fn catalog_preserves_msi_channels_and_unavailable_headers() {
        // Include unused lower temperature bits, negative values and fan sentinels.
        let words: [u16; 15] = [
            0x257f, 0x2580, 0x3400, 0, 0x2600, 0xff80, 0x8000, 0, 0xffff, 30_000, 0, 1051, 0, 1194,
            0,
        ];
        let responses: Vec<_> = words
            .into_iter()
            .flat_map(u16::to_be_bytes)
            .flat_map(|byte| [0xff, u64::from(byte)])
            .collect();
        let io = Fake::new(&responses);
        let mut inv = Inventory::default();
        Channels::append(&mut inv, Channels::read(&io, 0x290)).unwrap();
        assert_eq!(inv.sensors.len(), 15);
        let expected = [
            37.0, 37.5, 52.0, 0.0, 38.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1051.0, 0.0, 1194.0, 0.0,
        ];
        for (i, row) in inv.sensors.iter().enumerate() {
            let (kind, path, index) = if i < 7 {
                ("board", "temperature", i)
            } else {
                ("fan", "fan", i - 7)
            };
            assert_eq!(row.kind, kind);
            assert_eq!(row.id, format!("/lpc/nct6687d/0/{path}/{index}"));
            assert_eq!(row.device, "/lpc/nct6687d/0");
            assert_eq!(row.model, "Nuvoton NCT6687D");
            assert_eq!(row.value, (expected[i] > 0.0).then_some(expected[i]));
        }
        assert_eq!(inv.sensors[1].name, "System");
        assert_eq!(inv.sensors[11].name, "System Fan #3");
        assert_eq!(inv.sensors[13].name, "System Fan #5");

        io.assert_page_reads((0..14).chain(0x40..0x50));
    }

    #[test]
    fn failed_catalog_read_releases_page_and_discards_partial_sample() {
        let io = Fake::new(&[0xff, 37, 0xff, 0x80, 0xff]);
        let mut inv = Inventory::default();
        assert_eq!(
            Channels::append(&mut inv, Channels::read(&io, 0x290)),
            Err(Error::Invalid)
        );
        assert_eq!(inv.sensors.len(), 15);
        assert!(inv.sensors.iter().all(|sensor| sensor.value.is_none()));
        assert_eq!(
            io.calls.borrow().last(),
            Some(&(c"ioctl_pio_outb", vec![0x294, 0xff]))
        );
    }

    #[test]
    fn busy_page_is_never_forced_and_failed_data_read_releases_page() {
        let busy = Fake::new(&[1, 1]);
        assert!(matches!(page_byte(&busy, 0x290, 2), Err(Error::Busy)));
        assert!(busy
            .calls
            .borrow()
            .iter()
            .all(|(name, _)| *name == c"ioctl_pio_inb"));
        let failed = Fake::new(&[0xff]);
        assert!(page_byte(&failed, 0x290, 2).is_err());
        assert_eq!(
            failed.calls.borrow().last(),
            Some(&(c"ioctl_pio_outb", vec![0x294, 0xff]))
        );
    }
}
