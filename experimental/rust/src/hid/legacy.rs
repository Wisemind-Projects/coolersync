// SPDX-License-Identifier: MPL-2.0
//! Block updates when a legacy application or service may own the display.

use super::Check;
use std::ffi::c_void;
use std::mem::{size_of, size_of_val};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr::null;

const UNKNOWN: &str = "Cannot check for cooler app conflicts.";
const CONFLICT: &str = "Close the legacy cooler app and service.";

#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    name: [u16; 260],
}
const _: () = assert!(size_of::<ProcessEntry>() == 568);

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> RawHandle;
    fn Process32FirstW(snapshot: RawHandle, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: RawHandle, entry: *mut ProcessEntry) -> i32;
    fn GetLastError() -> u32;
}

fn legacy_name(image: &[u16]) -> bool {
    // Names on the blocklist are ASCII. Avoid decoding every process name.
    fn matches(wide: &[u16], ascii: &[u8]) -> bool {
        wide.len() == ascii.len()
            && wide.iter().zip(ascii).all(|(&unit, letter)| {
                u8::try_from(unit).is_ok_and(|byte| byte.eq_ignore_ascii_case(letter))
            })
    }
    let (stem, ext) = image.split_at(image.len().saturating_sub(4));
    let name = if matches(ext, b".exe") { stem } else { image };
    [
        "CPU COOLER V3.0",
        "CPU Server",
        "SendTemp",
        "HuskyWatercooler",
    ]
    .iter()
    .any(|candidate| matches(name, candidate.as_bytes()))
}

fn processes() -> Check<()> {
    const TH32CS_SNAPPROCESS: u32 = 2;
    const ERROR_NO_MORE_FILES: u32 = 18;
    // SAFETY: the snapshot only lists executable names. The valid snapshot
    // handle is owned here and the buffer is a Win64 PROCESSENTRY32W.
    unsafe {
        let raw = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if raw as isize == -1 || raw.is_null() {
            return Err(UNKNOWN);
        }
        let snapshot = OwnedHandle::from_raw_handle(raw);
        // All fields are integers and dwSize is required by Process32FirstW.
        let mut entry: ProcessEntry = std::mem::zeroed();
        entry.size = size_of::<ProcessEntry>() as u32;
        if Process32FirstW(snapshot.as_raw_handle(), &mut entry) == 0 {
            return Err(UNKNOWN);
        }
        loop {
            let end = entry
                .name
                .iter()
                .position(|&unit| unit == 0)
                .ok_or(UNKNOWN)?;
            if legacy_name(&entry.name[..end]) {
                return Err(CONFLICT);
            }
            if Process32NextW(snapshot.as_raw_handle(), &mut entry) == 0 {
                return if GetLastError() == ERROR_NO_MORE_FILES {
                    Ok(())
                } else {
                    Err(UNKNOWN)
                };
            }
        }
    }
}

type ScHandle = *mut c_void;

#[link(name = "advapi32")]
extern "system" {
    fn OpenSCManagerW(machine: *const u16, db: *const u16, access: u32) -> ScHandle;
    fn OpenServiceW(manager: ScHandle, name: *const u16, access: u32) -> ScHandle;
    fn QueryServiceStatusEx(
        service: ScHandle,
        level: u32,
        buffer: *mut u8,
        size: u32,
        needed: *mut u32,
    ) -> i32;
    fn CloseServiceHandle(handle: ScHandle) -> i32;
}

struct Service(ScHandle);
impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: SCM handles are not kernel handles and require this closer.
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn service() -> Check<()> {
    const SC_MANAGER_CONNECT: u32 = 1;
    const SERVICE_QUERY_STATUS: u32 = 4;
    const ERROR_SERVICE_DOES_NOT_EXIST: u32 = 1060;
    const SERVICE_STOPPED: u32 = 1;
    let name: Vec<_> = "tifSer".encode_utf16().chain([0]).collect();
    // SAFETY: local manager, terminated service name and query-only access.
    // SERVICE_STATUS_PROCESS consists of nine DWORDs, current state second.
    unsafe {
        let raw = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if raw.is_null() {
            return Err(UNKNOWN);
        }
        let manager = Service(raw);
        let raw = OpenServiceW(manager.0, name.as_ptr(), SERVICE_QUERY_STATUS);
        if raw.is_null() {
            return if GetLastError() == ERROR_SERVICE_DOES_NOT_EXIST {
                Ok(())
            } else {
                Err(UNKNOWN)
            };
        }
        let service = Service(raw);
        let mut status = [0u32; 9];
        let mut needed = 0;
        if QueryServiceStatusEx(
            service.0,
            0,
            status.as_mut_ptr().cast(),
            size_of_val(&status) as u32,
            &mut needed,
        ) == 0
        {
            return Err(UNKNOWN);
        }
        if status[1] != SERVICE_STOPPED {
            return Err(CONFLICT);
        }
    }
    Ok(())
}

pub(super) fn check() -> Check<()> {
    processes()?;
    service()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_exact_legacy_process_names() {
        let matches = |s: &str| legacy_name(&s.encode_utf16().collect::<Vec<_>>());
        for name in [
            "cpu cooler v3.0.EXE",
            "CPU Server.exe",
            "SendTemp",
            "HuskyWatercooler.exe",
        ] {
            assert!(matches(name));
        }
        assert!(!matches("SendTempBackup.exe"));
        assert!(!matches("CoolerSync.exe"));
    }
}
