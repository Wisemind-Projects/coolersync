// SPDX-License-Identifier: MPL-2.0
//! Native tooltips give compact controls and clipped sensor names a full label.
use super::{frame, wide, Handle, Key, Message, Rect, View, VIEW};
use crate::i18n::tr;
use std::ptr::{null, null_mut};

fn caption(key: Key, v: &View) -> String {
    let label = match key {
        Key::Settings => {
            if v.settings {
                "Dashboard"
            } else {
                "Settings"
            }
        }
        Key::Language => "Language",
        Key::Minimize => "Minimize",
        Key::Maximize => {
            if v.maximized {
                "Restore"
            } else {
                "Maximize"
            }
        }
        Key::Hide => "Keep running in the system tray",
        Key::Fan(i) => return v.fan_names[i].clone(),
        Key::Send => {
            if v.enabled {
                "Stop sending"
            } else {
                "Start sending"
            }
        }
        Key::Details => "Show or hide device details",
        Key::Resolve => return v.note.clone(),
        Key::Selector(i) => {
            let field = [
                "Graphics card",
                "CPU temperature source",
                "Motherboard temperature",
                "Fan or pump",
                "Polling interval",
                "Send at launch",
            ][i];
            return format!("{}  ·  {}", tr(field, v.pt), v.current[i]);
        }
        Key::Export => "Export report",
        Key::Startup => "Windows startup apps",
    };
    tr(label, v.pt).into()
}

#[repr(C)]
#[derive(Default)]
struct ToolInfo {
    size: u32,
    flags: u32,
    owner: Handle,
    id: usize,
    rect: Rect,
    instance: Handle,
    text: *mut u16,
    data: isize,
    reserved: Handle,
}
const _: () = assert!(std::mem::size_of::<ToolInfo>() == 72);

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(classes: *const [u32; 2]) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn SendMessageW(hwnd: Handle, id: u32, w: usize, l: isize) -> isize;
}

#[derive(Default)]
pub(super) struct Tips {
    window: Handle,
    tool: ToolInfo,
    text: Vec<u16>,
}

impl Tips {
    pub fn relay(&mut self, msg: &Message) {
        if !matches!(msg.id, 0x200..=0x205) {
            return;
        }
        let hit = frame::target(msg.window, msg.lparam);
        let (area, text) = if let Some((key, r)) = hit {
            (r, VIEW.with(|v| wide(&caption(key, &v.borrow()))))
        } else {
            (Rect::default(), Vec::new())
        };
        if self.window.is_null() && text.is_empty() {
            return;
        }
        // SAFETY: the UI thread owns the tooltip and the parent's lifetime spans
        // all calls. The UTF-16 allocation stays live until the tool is removed.
        unsafe {
            if self.window.is_null() {
                if InitCommonControlsEx(&[8, 4]) == 0 {
                    return;
                }
                self.window = super::CreateWindowExW(
                    8,
                    wide("tooltips_class32").as_ptr(),
                    null(),
                    0x80000003,
                    0,
                    0,
                    0,
                    0,
                    msg.window,
                    null_mut(),
                    super::GetModuleHandleW(null()),
                    null_mut(),
                );
                if self.window.is_null() {
                    return;
                }
                SendMessageW(self.window, 0x418, 0, 460); // TTM_SETMAXTIPWIDTH
            }
            if self.text != text || self.tool.rect != area {
                if !self.text.is_empty() {
                    SendMessageW(
                        self.window,
                        0x433,
                        0,
                        std::ptr::addr_of!(self.tool) as isize,
                    ); // DELTOOLW
                }
                self.text = text;
                self.tool = ToolInfo {
                    size: std::mem::size_of::<ToolInfo>() as u32,
                    flags: 0x100, // TTF_TRANSPARENT
                    owner: msg.window,
                    id: 1,
                    rect: area,
                    text: self.text.as_mut_ptr(),
                    ..Default::default()
                };
                if !self.text.is_empty() {
                    SendMessageW(
                        self.window,
                        0x432,
                        0,
                        std::ptr::addr_of!(self.tool) as isize,
                    ); // ADDTOOLW
                }
            }
            if !self.text.is_empty() {
                SendMessageW(self.window, 0x407, 0, msg as *const _ as isize); // RELAYEVENT
            }
        }
    }
}
impl Drop for Tips {
    fn drop(&mut self) {
        // SAFETY: any remaining tooltip is owned by this window thread.
        if !self.window.is_null() {
            unsafe {
                super::DestroyWindow(self.window);
            }
        }
    }
}

#[test]
fn localized_sensor_hint_includes_the_full_name() {
    let mut v = View {
        pt: true,
        ..Default::default()
    };
    v.current[1] = "Core (Tctl/Tdie)".into();
    assert_eq!(
        caption(Key::Selector(1), &v),
        "Temperatura da CPU  ·  Core (Tctl/Tdie)"
    );
}
