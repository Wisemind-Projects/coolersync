// SPDX-License-Identifier: MPL-2.0
//! User-initiated shell actions and the dashboard's per-session restore event.
use super::{wide, Handle};
use crate::i18n::tr;
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    mem::size_of,
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attrs: Handle, initial: i32, name: *const u16) -> Handle;
    fn CreateEventW(attrs: Handle, manual: i32, initial: i32, name: *const u16) -> Handle;
    fn SetEvent(event: Handle) -> i32;
    fn WaitForSingleObject(handle: Handle, timeout: u32) -> u32;
    fn GetLastError() -> u32;
    fn SetLastError(code: u32);
}

pub(super) struct Instance {
    reveal: OwnedHandle,
    _installer: OwnedHandle,
}

impl Instance {
    pub(super) fn acquire(hidden: bool) -> io::Result<Option<Self>> {
        Self::named(r"Local\CoolerSyncRust_Show_8666", hidden)
    }

    fn named(name: &str, hidden: bool) -> io::Result<Option<Self>> {
        const ERROR_ALREADY_EXISTS: u32 = 183;
        let name = wide(name);
        // SAFETY: capture last error immediately to distinguish creation from
        // opening an existing auto-reset event. Each success owns one handle.
        unsafe {
            SetLastError(0);
            let raw = CreateEventW(null_mut(), 0, 0, name.as_ptr());
            let error = GetLastError();
            if raw.is_null() {
                return Err(io::Error::from_raw_os_error(error as i32));
            }
            let event = OwnedHandle::from_raw_handle(raw);
            if error != ERROR_ALREADY_EXISTS {
                // Inno Setup checks a separate named mutex before replacing files.
                let setup_name = super::wide(r"Local\CoolerSyncRust_Desktop_8666");
                let lock = CreateMutexW(null_mut(), 0, setup_name.as_ptr());
                if lock.is_null() {
                    return Err(io::Error::last_os_error());
                }
                return Ok(Some(Self {
                    reveal: event,
                    _installer: OwnedHandle::from_raw_handle(lock),
                }));
            }
            if !hidden && SetEvent(event.as_raw_handle()) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(None)
    }

    pub(super) fn reveal_requested(&self) -> bool {
        // SAFETY: the event remains open during the nonblocking wait.
        unsafe { WaitForSingleObject(self.reveal.as_raw_handle(), 0) == 0 }
    }
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(owner: Handle, text: *const u16, caption: *const u16, flags: u32) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        owner: Handle,
        verb: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: Handle, flags: u32) -> i32;
    fn CoUninitialize();
}

// OPENFILENAMEW layout on Win64. Unused hook, template and reserved fields
// stay null. The system dialog neither installs a hook nor keeps any pointers.
#[repr(C)]
#[derive(Default)]
struct OpenFileName {
    size: u32,
    owner: Handle,
    instance: Handle,
    filter: *const u16,
    custom_filter: *mut u16,
    custom_capacity: u32,
    filter_index: u32,
    file: *mut u16,
    capacity: u32,
    file_title: *mut u16,
    title_capacity: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    extension_offset: u16,
    default_extension: *const u16,
    data: isize,
    hook: Handle,
    template: *const u16,
    reserved: Handle,
    reserved_word: u32,
    flags_ex: u32,
}
const _: () = assert!(size_of::<OpenFileName>() == 152);

#[link(name = "comdlg32")]
extern "system" {
    fn GetSaveFileNameW(dialog: *mut OpenFileName) -> i32;
    fn CommDlgExtendedError() -> u32;
}

struct Apartment;

impl Apartment {
    fn enter() -> io::Result<Self> {
        // SAFETY: shell extensions expect an STA. Balance both S_OK and S_FALSE
        // on this same UI thread, without touching a conflicting apartment.
        if unsafe { CoInitializeEx(null_mut(), 0x2 | 0x4) } < 0 {
            return Err(io::Error::other("Could not initialize Windows COM."));
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: construction succeeded on this thread.
        unsafe { CoUninitialize() };
    }
}

pub(super) fn alert(hwnd: Handle, text: &str, pt: bool) {
    // SAFETY: the owner and both NUL-terminated strings outlive this call.
    unsafe {
        MessageBoxW(
            hwnd,
            wide(tr(text, pt)).as_ptr(),
            wide("CoolerSync").as_ptr(),
            0x30,
        );
    }
}

pub(super) fn startup(hwnd: Handle, pt: bool) {
    // Only open the Windows settings page. Do not modify any startup entries.
    let apartment = Apartment::enter();
    // SAFETY: the verb and URI are fixed and terminated. No command arguments.
    if apartment.is_err()
        || unsafe {
            ShellExecuteW(
                hwnd,
                wide("open").as_ptr(),
                wide("ms-settings:startupapps").as_ptr(),
                null(),
                null(),
                1,
            )
        } <= 32
    {
        alert(hwnd, "Open Startup in Windows Settings.", pt);
    }
}

pub(super) fn export(hwnd: Handle, json: &serde_json::Value, pt: bool) {
    let result = save_dialog(hwnd, pt).and_then(|path| match path {
        Some(path) => write_report(&path, json),
        None => Ok(()),
    });
    if result.is_err() {
        alert(hwnd, "Could not save the report.", pt);
    }
}

fn save_dialog(hwnd: Handle, pt: bool) -> io::Result<Option<PathBuf>> {
    const OVERWRITE_PROMPT: u32 = 0x2;
    const HIDE_READ_ONLY: u32 = 0x4;
    const NO_CHANGE_DIR: u32 = 0x8;
    const PATH_MUST_EXIST: u32 = 0x800;
    const NO_READ_ONLY_RETURN: u32 = 0x8000;
    const EXPLORER: u32 = 0x80000;
    const DONT_ADD_TO_RECENT: u32 = 0x0200_0000;

    let _apartment = Apartment::enter()?;
    let mut file = wide("CoolerSync-report.json");
    file.resize(32768, 0);
    let filter = wide("JSON (*.json)\0*.json\0");
    let extension = wide("json");
    let title = wide(tr("Export report", pt));
    let mut dialog = OpenFileName {
        size: size_of::<OpenFileName>() as u32,
        owner: hwnd,
        title: title.as_ptr(),
        filter: filter.as_ptr(),
        filter_index: 1,
        file: file.as_mut_ptr(),
        capacity: file.len() as u32,
        default_extension: extension.as_ptr(),
        flags: EXPLORER
            | OVERWRITE_PROMPT
            | HIDE_READ_ONLY
            | NO_CHANGE_DIR
            | PATH_MUST_EXIST
            | NO_READ_ONLY_RETURN
            | DONT_ADD_TO_RECENT,
        ..Default::default()
    };
    // SAFETY: all strings and the writable UTF-16 buffer remain live until
    // the modal dialog closes. A zero extended error indicates cancellation.
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err(io::Error::other("Save dialog failed."))
        };
    }
    let len = file
        .iter()
        .position(|&c| c == 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(Some(PathBuf::from(OsString::from_wide(&file[..len]))))
}

fn write_report(path: &Path, json: &serde_json::Value) -> io::Result<()> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        || path
            .file_name()
            .is_none_or(|name| name.to_string_lossy().contains(':'))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Serialize first. Only replace a confirmed destination after writing the
    // whole report successfully, so a full disk cannot truncate a prior report.
    let data = serde_json::to_vec_pretty(json)?;
    let temp = path.with_file_name(format!(".CoolerSync-report-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&temp)?;
    let written = file.write_all(&data).and_then(|_| file.sync_all());
    drop(file);
    let result = written.and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_second_launch_signals_the_first_once() {
        let name = format!(r"Local\CoolerSyncRust_Test_{}", std::process::id());
        let first = Instance::named(&name, true).unwrap().unwrap();
        assert!(Instance::named(&name, true).unwrap().is_none());
        assert!(!first.reveal_requested());
        assert!(Instance::named(&name, false).unwrap().is_none());
        assert!(first.reveal_requested());
        assert!(!first.reveal_requested());
        drop(first);
        assert!(Instance::named(&name, false).unwrap().is_some());
    }

    #[test]
    fn export_preserves_utf8_and_refuses_non_json_destinations() {
        let dir =
            std::env::temp_dir().join(format!("CoolerSync-export-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("relatório.JSON");
        let data = serde_json::json!({"leitura":"39 °C","placa-mãe":"Teste"});
        assert!(write_report(&dir.join("report.exe"), &data).is_err());
        assert!(write_report(&dir.join("report.exe:stream.json"), &data).is_err());
        fs::write(&path, "old content").unwrap();
        write_report(&path, &data).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&saved).unwrap(),
            data
        );
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
