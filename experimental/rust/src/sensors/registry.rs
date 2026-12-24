// SPDX-License-Identifier: MPL-2.0
//! Only the Rust app's per-user preferences. Never write the installed app's settings.
use std::{ffi::c_void, io, ptr::null_mut};

const HKCU: isize = 0x80000001u32 as i32 as isize;
const PATH: &str = r"Software\CoolerSync\Rust";
const CAPACITY: usize = 32768;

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
    fn RegCreateKeyExW(
        key: isize,
        subkey: *const u16,
        reserved: u32,
        class: *mut u16,
        options: u32,
        access: u32,
        security: *mut c_void,
        result: *mut isize,
        disposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        key: isize,
        name: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        bytes: u32,
    ) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub(super) fn read(name: &str) -> Option<String> {
    const RRF_RT_REG_SZ: u32 = 2;
    let mut buf = vec![0u16; CAPACITY];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: both strings are terminated and remain live through the call. The
    // capacity is in bytes and RegGetValueW ensures a terminating NUL for REG_SZ.
    let status = unsafe {
        RegGetValueW(
            HKCU,
            wide(PATH).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 || bytes < 2 || !bytes.is_multiple_of(2) {
        return None;
    }
    String::from_utf16(&buf[..bytes as usize / 2 - 1]).ok()
}

pub(super) fn write(name: &str, text: &str) -> io::Result<()> {
    const KEY_SET_VALUE: u32 = 2;
    const REG_SZ: u32 = 1;
    let value = wide(text);
    if value.len() > CAPACITY {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let name = wide(name);
    let mut key = 0;
    // SAFETY: the fixed path is NUL-terminated. Optional parameters are null.
    // The handle obtained on success is closed once, including on write errors.
    let status = unsafe {
        RegCreateKeyExW(
            HKCU,
            wide(PATH).as_ptr(),
            0,
            null_mut(),
            0,
            KEY_SET_VALUE,
            null_mut(),
            &mut key,
            null_mut(),
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status));
    }
    // SAFETY: both buffers outlive the call. Byte count includes the final NUL.
    let status = unsafe {
        let code = RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        );
        RegCloseKey(key);
        code
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status));
    }
    Ok(())
}
