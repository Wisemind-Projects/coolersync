// SPDX-License-Identifier: MPL-2.0
//! Win32 HID collections. No input reports, feature requests or retries on write.

use super::{legacy, Access, Backend, Check, Profile};
use crate::windows::SystemLibrary;
use std::ffi::c_void;
use std::mem::{size_of, transmute};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr::{null, null_mut};

const BUSY: &str = "Cooler display in use.";
const UNAVAILABLE: &str = "USB interface unavailable.";
const DESCRIPTOR: &str = "Cannot verify USB descriptor.";
const ERROR_ALREADY_EXISTS: u32 = 183;

#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(attrs: *mut c_void, manual: i32, initial: i32, name: *const u16) -> RawHandle;
    fn GetLastError() -> u32;
    fn SetLastError(code: u32);
    fn WaitForSingleObject(handle: RawHandle, timeout: u32) -> u32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        attrs: *mut c_void,
        disposition: u32,
        flags: u32,
        template: RawHandle,
    ) -> RawHandle;
    fn WriteFile(
        file: RawHandle,
        buffer: *const u8,
        bytes: u32,
        written: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct Attributes {
    size: u32,
    vid: u16,
    pid: u16,
    version: u16,
}

#[repr(C)]
#[derive(Default)]
struct Caps {
    usage: u16,
    page: u16,
    input: u16,
    output: u16,
    feature: u16,
    // HIDP_CAPS has 17 reserved words followed by ten capability counts.
    rest: [u16; 27],
}

// Layout checks for Win64. HidD routines return BOOLEAN (u8), not BOOL (i32).
const _: () = assert!(size_of::<Attributes>() == 12);
const _: () = assert!(size_of::<Caps>() == 64);
type Guid = [u32; 4];
type HidGuid = unsafe extern "system" fn(*mut Guid);
type ListSize = unsafe extern "system" fn(*mut u32, *mut Guid, *const u16, u32) -> u32;
type List = unsafe extern "system" fn(*mut Guid, *const u16, *mut u16, u32, u32) -> u32;
type GetAttributes = unsafe extern "system" fn(RawHandle, *mut Attributes) -> u8;
type GetData = unsafe extern "system" fn(RawHandle, *mut *mut c_void) -> u8;
type FreeData = unsafe extern "system" fn(*mut c_void) -> u8;
type GetCaps = unsafe extern "system" fn(*mut c_void, *mut Caps) -> i32;

pub(super) struct Windows {
    _hid: SystemLibrary,
    _cfg: SystemLibrary,
    guid: Guid,
    list_size: ListSize,
    list: List,
    get_attributes: GetAttributes,
    get_data: GetData,
    free_data: FreeData,
    get_caps: GetCaps,
}

impl Windows {
    pub(super) fn load() -> Check<Self> {
        let hid = SystemLibrary::load(c"hid.dll").ok_or(UNAVAILABLE)?;
        let cfg = SystemLibrary::load(c"cfgmgr32.dll").ok_or(UNAVAILABLE)?;
        // SAFETY: function signatures match hidsdi.h, hidpi.h and cfgmgr32.h.
        // Both DLL references remain alive for the lifetime of these exports.
        unsafe {
            let get_guid =
                transmute::<RawHandle, HidGuid>(hid.symbol(c"HidD_GetHidGuid").ok_or(UNAVAILABLE)?);
            let mut guid = [0; 4];
            get_guid(&mut guid);
            Ok(Self {
                list_size: transmute::<RawHandle, ListSize>(
                    cfg.symbol(c"CM_Get_Device_Interface_List_SizeW")
                        .ok_or(UNAVAILABLE)?,
                ),
                list: transmute::<RawHandle, List>(
                    cfg.symbol(c"CM_Get_Device_Interface_ListW")
                        .ok_or(UNAVAILABLE)?,
                ),
                get_attributes: transmute::<RawHandle, GetAttributes>(
                    hid.symbol(c"HidD_GetAttributes").ok_or(UNAVAILABLE)?,
                ),
                get_data: transmute::<RawHandle, GetData>(
                    hid.symbol(c"HidD_GetPreparsedData").ok_or(UNAVAILABLE)?,
                ),
                free_data: transmute::<RawHandle, FreeData>(
                    hid.symbol(c"HidD_FreePreparsedData").ok_or(UNAVAILABLE)?,
                ),
                get_caps: transmute::<RawHandle, GetCaps>(
                    hid.symbol(c"HidP_GetCaps").ok_or(UNAVAILABLE)?,
                ),
                _hid: hid,
                _cfg: cfg,
                guid,
            })
        }
    }

    fn profile(&self, device: &OwnedHandle) -> Check<(Profile, u16)> {
        const HIDP_STATUS_SUCCESS: i32 = 0x110000;
        let mut attrs = Attributes {
            size: size_of::<Attributes>() as u32,
            ..Default::default()
        };
        let mut caps = Caps::default();
        let mut data = null_mut();
        // SAFETY: the device stays open, output layouts are checked above and
        // no return path skips HidD_FreePreparsedData after successful allocation.
        unsafe {
            if (self.get_attributes)(device.as_raw_handle(), &mut attrs) == 0
                || (self.get_data)(device.as_raw_handle(), &mut data) == 0
                || data.is_null()
            {
                return Err(DESCRIPTOR);
            }
            let status = (self.get_caps)(data, &mut caps);
            if (self.free_data)(data) == 0 || status != HIDP_STATUS_SUCCESS {
                return Err(DESCRIPTOR);
            }
        }
        Ok((
            Profile {
                vid: attrs.vid,
                pid: attrs.pid,
                page: caps.page,
                usage: caps.usage,
                input: caps.input,
                output: caps.output,
                feature: caps.feature,
            },
            attrs.version,
        ))
    }
}

impl Backend for Windows {
    type Signal = OwnedHandle;
    type Device = OwnedHandle;

    fn reserve(&self) -> Check<OwnedHandle> {
        // Same manual-reset event as DisplayOutput.Signal in the C# app.
        let name: Vec<_> = r"Local\HuskyDisplay_Stop_AA88_8666"
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: the string is NUL-terminated. Capture the last error even
        // on success to distinguish an existing event from a newly created one.
        unsafe {
            SetLastError(0);
            let handle = CreateEventW(null_mut(), 1, 0, name.as_ptr());
            let error = GetLastError();
            if handle.is_null() {
                return Err("Cannot reserve cooler display.");
            }
            let event = OwnedHandle::from_raw_handle(handle);
            if error == ERROR_ALREADY_EXISTS {
                return Err(BUSY);
            }
            Ok(event)
        }
    }

    fn ensure_running(&self, event: &OwnedHandle) -> Check<()> {
        // SAFETY: the event handle is borrowed throughout the nonblocking wait.
        match unsafe { WaitForSingleObject(event.as_raw_handle(), 0) } {
            0x102 => Ok(()), // WAIT_TIMEOUT: no stop requested
            0 => Err("Display updates stopped."),
            _ => Err("Cannot check display stop signal."),
        }
    }

    fn interfaces(&self) -> Check<Vec<u16>> {
        const PRESENT: u32 = 0;
        const CR_BUFFER_SMALL: u32 = 0x1a;
        let mut guid = self.guid;
        // A hot-plug can change the list size between the two calls.
        for _ in 0..3 {
            let mut size = 0;
            // SAFETY: lengths and buffer capacity are in UTF-16 code units.
            // A null device instance requests all present HID collections.
            unsafe {
                if (self.list_size)(&mut size, &mut guid, null(), PRESENT) != 0
                    || !(1..=1_048_576).contains(&size)
                {
                    return Err(UNAVAILABLE);
                }
                let mut paths = vec![0; size as usize];
                match (self.list)(&mut guid, null(), paths.as_mut_ptr(), size, PRESENT) {
                    0 => return Ok(paths),
                    CR_BUFFER_SMALL => continue,
                    _ => return Err(UNAVAILABLE),
                }
            }
        }
        Err(UNAVAILABLE)
    }

    fn conflicts(&self) -> Check<()> {
        legacy::check()
    }

    fn open(&self, path: &[u16], access: Access) -> Check<(OwnedHandle, Profile, u16)> {
        const GENERIC_WRITE: u32 = 0x4000_0000;
        const OPEN_EXISTING: u32 = 3;
        let (rights, share) = match access {
            Access::Metadata => (0, 3), // FILE_SHARE_READ | FILE_SHARE_WRITE
            Access::Exclusive => (GENERIC_WRITE, 0),
        };
        if path.last() != Some(&0) {
            return Err(UNAVAILABLE);
        }
        // SAFETY: the path is terminated and comes from the live interface list.
        // Only an existing, synchronous handle is transferred to OwnedHandle.
        let device = unsafe {
            let raw = CreateFileW(
                path.as_ptr(),
                rights,
                share,
                null_mut(),
                OPEN_EXISTING,
                0,
                null_mut(),
            );
            if raw as isize == -1 || raw.is_null() {
                return Err(match GetLastError() {
                    5 => "USB access denied.",
                    32 | 33 => BUSY,
                    _ => UNAVAILABLE,
                });
            }
            OwnedHandle::from_raw_handle(raw)
        };
        let (profile, version) = self.profile(&device)?;
        Ok((device, profile, version))
    }

    fn write(&self, device: &OwnedHandle, report: &[u8; 11]) -> Check<u32> {
        let mut written = 0;
        // SAFETY: the exclusive handle is synchronous, and report and written
        // remain valid for the entire request. Never retry a partial write.
        let ok = unsafe {
            WriteFile(
                device.as_raw_handle(),
                report.as_ptr(),
                report.len() as u32,
                &mut written,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err("USB write failed.");
        }
        Ok(written)
    }
}
