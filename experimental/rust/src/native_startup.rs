// SPDX-License-Identifier: MPL-2.0
//! Standard-user login entry. The installer owns and validates the fixed
//! on-demand task. No user-controlled arguments are forwarded to it.
#![windows_subsystem = "windows"]
use std::{
    ffi::OsString,
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::PathBuf,
    process::{Command, ExitCode},
    time::Duration,
};

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemDirectoryW(buffer: *mut u16, capacity: u32) -> u32;
}

const TASK: &str = r"\CoolerSync Rust Native - Dashboard (8BFCDE59)";
fn scheduler() -> Option<PathBuf> {
    let mut buf = [0u16; 512];
    // SAFETY: the capacity is in UTF-16 code units. Reject truncated paths.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    let dir = PathBuf::from(OsString::from_wide(&buf[..n]));
    dir.is_absolute().then(|| dir.join("schtasks.exe"))
}
fn main() -> ExitCode {
    let Some(exe) = scheduler() else {
        return ExitCode::FAILURE;
    };
    std::thread::sleep(Duration::from_secs(15));
    match Command::new(exe)
        .args(["/Run", "/TN", TASK])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .status()
    {
        Ok(code) if code.success() => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_the_system_scheduler_and_installed_task() {
        assert!(scheduler().unwrap().ends_with("schtasks.exe"));
        let setup = include_str!("../../../Source/CoolerSync.iss");
        assert!(setup.contains(&format!("JobName = '{}';", &TASK[1..])));
    }
}
