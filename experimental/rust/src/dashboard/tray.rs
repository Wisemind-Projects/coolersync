// SPDX-License-Identifier: MPL-2.0
//! One notification icon owned by the dashboard's UI thread.
use super::{wide, Handle};
use std::{io, mem::size_of, ptr::null};

// Default Shell callback format: wParam is the icon ID and lParam is the
// mouse message. Do not opt in to the packed NOTIFYICON_VERSION_4 format.
pub(super) const CALLBACK: u32 = 0x8000 + 0x66; // WM_APP + 0x66
const ICON_ID: u32 = 1;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETFOCUS: u32 = 3;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;

pub(super) enum Action {
    Open,
    Toggle,
    Exit,
}

pub(super) struct Tray {
    window: Handle,
    icon: Handle,
    taskbar_created: u32,
    bench: bool,
    tip: [u16; 128],
    registered: bool,
}

fn tooltip(text: &str) -> [u16; 128] {
    let mut tip = [0; 128];
    let mut used = 0;
    for ch in text.chars() {
        // Leave room for NUL and never split a UTF-16 surrogate pair.
        if ch == '\0' || used + ch.len_utf16() >= tip.len() {
            break;
        }
        used += ch.encode_utf16(&mut tip[used..]).len();
    }
    tip
}

impl Tray {
    pub(super) fn new(hwnd: Handle, icon: Handle, bench: bool) -> io::Result<Self> {
        if hwnd.is_null() || icon.is_null() {
            return Err(io::Error::other("Missing dashboard window or tray icon"));
        }
        // SAFETY: the UTF-16 name remains valid until registration returns.
        let taskbar_created = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
        if taskbar_created == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut tray = Self {
            window: hwnd,
            icon,
            taskbar_created,
            bench,
            tip: tooltip(if bench {
                "CoolerSync benchmark"
            } else {
                "CoolerSync"
            }),
            registered: false,
        };
        // Explorer normally runs at medium integrity. Allow only its restart
        // broadcast on this window. No menu command is exposed by this filter.
        const MSGFLT_ALLOW: u32 = 1;
        // SAFETY: hwnd belongs to this process. No optional output is requested.
        unsafe {
            ChangeWindowMessageFilterEx(hwnd, taskbar_created, MSGFLT_ALLOW, std::ptr::null_mut())
        };
        tray.recreate()?;
        Ok(tray)
    }

    pub(super) fn taskbar_created(&self) -> u32 {
        self.taskbar_created
    }

    fn notify(&self, operation: u32, flags: u32) -> bool {
        // SAFETY: all fields are integers, integer arrays or raw handles.
        // Zero initializes unused state, balloon and GUID fields.
        let mut data: NotifyIconData = unsafe { std::mem::zeroed() };
        data.size = size_of::<NotifyIconData>() as u32;
        data.window = self.window;
        data.id = ICON_ID;
        data.flags = flags;
        data.callback = CALLBACK;
        data.icon = self.icon;
        data.tip = self.tip;
        // SAFETY: the Shell consumes this structure synchronously. The window
        // class owns the borrowed HICON until after Tray is dropped.
        unsafe { Shell_NotifyIconW(operation, &data) != 0 }
    }

    pub(super) fn recreate(&mut self) -> io::Result<()> {
        let flags = NIF_ICON | NIF_TIP | if self.bench { 0 } else { NIF_MESSAGE };
        // TaskbarCreated also fires on some DPI changes, when the icon may
        // still exist. Refresh that entry if the Shell declines to add it.
        self.registered = self.notify(NIM_ADD, flags) || self.notify(NIM_MODIFY, flags);
        if !self.registered {
            return Err(io::Error::other(
                "Could not register the CoolerSync tray icon",
            ));
        }
        Ok(())
    }

    pub(super) fn update(&mut self, text: &str) -> io::Result<()> {
        let tip = tooltip(text);
        if self.registered && self.tip == tip {
            return Ok(());
        }
        self.tip = tip;
        if self.registered && self.notify(NIM_MODIFY, NIF_TIP) {
            return Ok(());
        }
        self.recreate()
    }

    pub(super) fn menu(&self, sending: bool, ready: bool) -> Option<Action> {
        if self.bench || !self.registered {
            return None;
        }
        const MF_GRAYED: u32 = 1;
        const MF_SEPARATOR: u32 = 0x800;
        const TPM_RIGHTBUTTON: u32 = 2;
        const TPM_NONOTIFY: u32 = 0x80;
        const TPM_RETURNCMD: u32 = 0x100;
        let toggle = if sending {
            "Stop sending"
        } else {
            "Start sending"
        };
        let state = if sending || ready { 0 } else { MF_GRAYED };
        let mut cursor = Point { x: 0, y: 0 };
        // SAFETY: cursor is writable. The menu is owned locally, strings are
        // copied by AppendMenuW, and the window is owned by this same thread.
        let command = unsafe {
            if GetCursorPos(&mut cursor) == 0 {
                return None;
            }
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            let complete = AppendMenuW(menu, 0, 1, wide("Open dashboard").as_ptr()) != 0
                && AppendMenuW(menu, state, 2, wide(toggle).as_ptr()) != 0
                && AppendMenuW(menu, MF_SEPARATOR, 0, null()) != 0
                && AppendMenuW(menu, 0, 3, wide("Exit CoolerSync").as_ptr()) != 0;
            let id = if complete {
                SetForegroundWindow(self.window);
                let selected = TrackPopupMenu(
                    menu,
                    TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                    cursor.x,
                    cursor.y,
                    0,
                    self.window,
                    null(),
                );
                // WM_NULL lets Windows dismiss subsequent tray menus correctly.
                PostMessageW(self.window, 0, 0, 0);
                selected
            } else {
                0
            };
            DestroyMenu(menu);
            id
        };
        match command {
            1 => Some(Action::Open),
            2 if sending || ready => Some(Action::Toggle),
            3 => Some(Action::Exit),
            _ => {
                self.notify(NIM_SETFOCUS, 0);
                None
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.notify(NIM_DELETE, 0);
        const MSGFLT_RESET: u32 = 0;
        // SAFETY: reset only the broadcast filter set on this window in new().
        unsafe {
            ChangeWindowMessageFilterEx(
                self.window,
                self.taskbar_created,
                MSGFLT_RESET,
                std::ptr::null_mut(),
            );
        }
    }
}

// Windows x64 NOTIFYICONDATAW, including the full tooltip and optional fields.
#[repr(C)]
struct NotifyIconData {
    size: u32,
    window: Handle,
    id: u32,
    flags: u32,
    callback: u32,
    icon: Handle,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout_or_version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: [u32; 4],
    balloon_icon: Handle,
}
const _: () = assert!(size_of::<NotifyIconData>() == 976);

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(operation: u32, data: *const NotifyIconData) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn ChangeWindowMessageFilterEx(
        window: Handle,
        message: u32,
        action: u32,
        change: Handle,
    ) -> i32;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, label: *const u16) -> i32;
    fn DestroyMenu(menu: Handle) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetForegroundWindow(window: Handle) -> i32;
    fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        window: Handle,
        exclude: *const std::ffi::c_void,
    ) -> i32;
    fn PostMessageW(window: Handle, message: u32, wparam: usize, lparam: isize) -> i32;
}
