// SPDX-License-Identifier: MPL-2.0
//! One notification icon owned by the dashboard's UI thread.
use super::{wide, Handle};
use crate::i18n::tr;
use std::{io, mem::size_of};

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

    pub(super) fn balloon(&self, text: &str, warning: bool) {
        if !self.registered || self.bench {
            return;
        }
        // SAFETY: NOTIFYICONDATAW contains only handles, scalars and arrays.
        let mut data: NotifyIconData = unsafe { std::mem::zeroed() };
        data.size = size_of::<NotifyIconData>() as u32;
        data.window = self.window;
        data.id = ICON_ID;
        data.flags = 0x10; // NIF_INFO
        data.info_flags = if warning { 2 } else { 1 };
        data.timeout_or_version = 4000;
        data.info_title[..10].copy_from_slice(&wide("CoolerSync")[..10]);
        data.info[..128].copy_from_slice(&tooltip(text));
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    pub(super) fn menu(&self, sending: bool, ready: bool, pt: bool) -> Option<Action> {
        if self.bench || !self.registered {
            return None;
        }
        let toggle = if sending {
            "Stop sending"
        } else {
            "Start sending"
        };
        let mut cursor = Point::default();
        // SAFETY: the calling thread owns the window. WM_NULL dismisses
        // subsequent tray menus correctly after returning from the modal loop.
        let command = unsafe {
            if GetCursorPos(&mut cursor) == 0 {
                return None;
            }
            SetForegroundWindow(self.window);
            let selected = super::popup::tray(
                self.window,
                cursor.x,
                cursor.y,
                [
                    tr("Open dashboard", pt),
                    tr(toggle, pt),
                    tr("Exit CoolerSync", pt),
                ],
                sending || ready,
            );
            PostMessageW(self.window, 0, 0, 0);
            selected
        };
        match command {
            1 => Some(Action::Open),
            2 if sending || ready => Some(Action::Toggle),
            4 => Some(Action::Exit),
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

use super::frame::Point;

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
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetForegroundWindow(window: Handle) -> i32;
    fn PostMessageW(window: Handle, message: u32, wparam: usize, lparam: isize) -> i32;
}
