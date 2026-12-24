// SPDX-License-Identifier: MPL-2.0
//! Windows owns keyboard navigation, capture, dismissal and scrolling. Paint
//! menu rows with the same fonts, colors and metrics as the settings page.
use super::{paint, DeleteObject, Handle, Rect};
use crate::sensors::Choice;
use std::{cell::RefCell, mem::size_of};

const WM_DRAWITEM: u32 = 0x002b;
const WM_MEASUREITEM: u32 = 0x002c;
const ODT_MENU: u32 = 1;
const ODS_SELECTED: u32 = 1;
const TAG: usize = 0x4353_796e_6300_0000;

struct Row {
    label: String,
    checked: bool,
    enabled: bool,
}

struct Popup {
    menu: Handle,
    brush: Handle,
    width: u32,
    height: u32,
    rows: Vec<Row>,
}

thread_local! {
    // No UI model borrow survives entry to the native modal loop.
    static ACTIVE: RefCell<Option<Popup>> = const { RefCell::new(None) };
}

impl Drop for Popup {
    fn drop(&mut self) {
        // SAFETY: this menu owns no submenus. It borrows our brush until destroyed.
        unsafe {
            DestroyMenu(self.menu);
            if !self.brush.is_null() {
                DeleteObject(self.brush);
            }
        }
    }
}

impl Popup {
    fn new(choices: &[Choice], width: u32, height: u32, max_height: u32) -> Option<Self> {
        let rows = choices
            .iter()
            .map(|c| Row {
                label: c.label.clone(),
                checked: c.checked,
                enabled: c.enabled,
            })
            .collect();
        Self::from_rows(rows, width, height, max_height)
    }
    fn from_rows(choices: Vec<Row>, width: u32, height: u32, max_height: u32) -> Option<Self> {
        // SAFETY: The menu copies each UTF-16 label synchronously. Item data
        // contains only a numeric tag, never a pointer into the choices array.
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            let mut popup = Self {
                menu,
                brush: CreateSolidBrush(0x201d1b), // Art.Surface in COLORREF order
                width,
                height,
                rows: Vec::with_capacity(choices.len()),
            };
            let info = MenuInfo {
                size: size_of::<MenuInfo>() as u32,
                mask: 0x13,         // MIM_MAXHEIGHT | MIM_BACKGROUND | MIM_STYLE
                style: 0x8000_0000, // MNS_NOCHECK. The tick belongs on the right.
                max_height,
                background: popup.brush,
                help: 0,
                data: 0,
            };
            if popup.brush.is_null() || SetMenuInfo(menu, &info) == 0 {
                return None;
            }
            for (i, choice) in choices.into_iter().enumerate() {
                let label = choice.label.replace(['\0', '\t', '\n', '\r'], " ");
                let mut name = super::wide(&label.replace('&', "&&"));
                let mut item: MenuItem = std::mem::zeroed();
                item.size = size_of::<MenuItem>() as u32;
                // MIIM_FTYPE | MIIM_STRING | MIIM_DATA | MIIM_ID | MIIM_STATE.
                // Preserve actual menu text for assistive technologies.
                item.mask = 0x163;
                item.kind = 0x100; // MFT_OWNERDRAW
                item.state =
                    if choice.enabled { 0 } else { 3 } | if choice.checked { 8 } else { 0 };
                item.id = i as u32 + 1;
                item.data = TAG + i;
                item.text = name.as_mut_ptr();
                item.chars = (name.len() - 1) as u32;
                if InsertMenuItemW(menu, i as u32, 1, &item) == 0 {
                    return None;
                }
                popup.rows.push(Row {
                    label,
                    checked: choice.checked,
                    enabled: choice.enabled,
                });
            }
            Some(popup)
        }
    }

    fn row(&self, kind: u32, id: u32, tag: usize) -> Option<&Row> {
        let index = id.checked_sub(1)? as usize;
        if kind != ODT_MENU || tag != TAG + index {
            return None;
        }
        self.rows.get(index)
    }
}

/// # Safety
/// Called only from window_proc with the original Win32 message parameters.
/// For ODT_MENU, Windows supplies a MEASUREITEMSTRUCT or DRAWITEMSTRUCT for
/// the duration of this synchronous callback. Never dereference itemData.
pub(super) unsafe fn message(msg: u32, w: usize, l: isize) -> Option<isize> {
    if !matches!(msg, WM_MEASUREITEM | WM_DRAWITEM) || w != 0 || l == 0 {
        return None;
    }
    ACTIVE.with(|slot| {
        let current = slot.try_borrow().ok()?;
        let popup = current.as_ref()?;
        if msg == WM_MEASUREITEM {
            // SAFETY: see the message contract above. Only fill the two output fields.
            let m = unsafe { &mut *(l as *mut MeasureItem) };
            let row = popup.row(m.kind, m.id, m.data)?;
            m.width = popup.width;
            m.height = if row.label.is_empty() {
                10
            } else {
                popup.height
            };
            return Some(1);
        }
        // SAFETY: Windows owns the structure and borrows the DC for this row only.
        let d = unsafe { &*(l as *const DrawItem) };
        if d.menu != popup.menu || d.dc.is_null() {
            return None;
        }
        let row = popup.row(d.kind, d.id, d.data)?;
        if row.label.is_empty() {
            return paint::menu_separator(d.dc, &d.rect).then_some(1);
        }
        paint::menu_row(
            d.dc,
            &d.rect,
            &row.label,
            row.checked,
            d.state & ODS_SELECTED != 0,
            row.enabled,
        )
        .then_some(1)
    })
}

pub(super) fn tray(hwnd: Handle, x: i32, y: i32, labels: [&str; 3], toggle_enabled: bool) -> u32 {
    if ACTIVE.with(|s| s.borrow().is_some()) {
        return 0;
    }
    let rows = [labels[0], labels[1], "", labels[2]]
        .into_iter()
        .enumerate()
        .map(|(i, label)| Row {
            label: label.into(),
            enabled: i != 2 && (i != 1 || toggle_enabled),
            checked: false,
        })
        .collect();
    let Some(popup) = Popup::from_rows(rows, 192, 37, 180) else {
        return 0;
    };
    let menu = popup.menu;
    ACTIVE.with(|s| s.replace(Some(popup)));
    // SAFETY: The window and menu belong to the calling thread. Return the
    // selected id directly, without dispatching an independent WM_COMMAND.
    let command = unsafe { TrackPopupMenuEx(menu, 0x182, x, y, hwnd, std::ptr::null()) };
    drop(ACTIVE.with(|s| s.take()));
    command
}

pub(super) fn select(hwnd: Handle, anchor: Rect, choices: &[Choice]) -> Option<usize> {
    if choices.is_empty()
        || choices.len() > u16::MAX as usize
        || ACTIVE.with(|s| s.borrow().is_some())
    {
        return None;
    }
    let width = (anchor.2 - anchor.0).max(132);
    let (height, gap) = if width == 132 { (37, 5) } else { (36, 4) };
    let mut tl = [anchor.0, anchor.1];
    let mut br = [anchor.2, anchor.3];
    // SAFETY: caller owns hwnd, and each point is two signed 32-bit coordinates.
    unsafe {
        if ClientToScreen(hwnd, &mut tl) == 0 || ClientToScreen(hwnd, &mut br) == 0 {
            return None;
        }
    }
    let work = super::frame::area_for_rect(&Rect(tl[0], tl[1], br[0], br[1]))?;
    let below = work.3 - br[1] - gap;
    let above = tl[1] - work.1 - gap;
    let up = choices.len() as i32 * height + 8 > below && above > below;
    let limit = if up { above } else { below }.max(height + 8);
    let popup = Popup::new(choices, width as u32, height as u32, limit as u32)?;
    let menu = popup.menu;
    ACTIVE.with(|s| s.replace(Some(popup)));
    let args = TrackParams {
        size: size_of::<TrackParams>() as u32,
        avoid: Rect(tl[0], tl[1] - gap, br[0], br[1] + gap),
    };
    let flags = 0x148 | if up { 0x20 } else { 0 }; // RETURNCMD | RIGHTALIGN | VERTICAL
    let y = if up { tl[1] - gap } else { br[1] + gap };
    // SAFETY: the thread-local menu and drawing resources outlive the native loop.
    let result = unsafe { TrackPopupMenuEx(menu, flags, br[0], y, hwnd, &args) };
    drop(ACTIVE.with(|s| s.take()));
    let index = result.checked_sub(1)? as usize;
    choices.get(index)?.enabled.then_some(index)
}

// Win32 x64 layout, including pointer-sized menu data and padding.
#[repr(C)]
struct MenuInfo {
    size: u32,
    mask: u32,
    style: u32,
    max_height: u32,
    background: Handle,
    help: u32,
    data: usize,
}
#[repr(C)]
struct MenuItem {
    size: u32,
    mask: u32,
    kind: u32,
    state: u32,
    id: u32,
    submenu: Handle,
    checked: Handle,
    unchecked: Handle,
    data: usize,
    text: *mut u16,
    chars: u32,
    bitmap: Handle,
}
#[repr(C)]
struct MeasureItem {
    kind: u32,
    control: u32,
    id: u32,
    width: u32,
    height: u32,
    data: usize,
}
#[repr(C)]
struct DrawItem {
    kind: u32,
    control: u32,
    id: u32,
    action: u32,
    state: u32,
    menu: Handle,
    dc: Handle,
    rect: Rect,
    data: usize,
}
#[repr(C)]
struct TrackParams {
    size: u32,
    avoid: Rect,
}
const _: () = assert!(
    size_of::<MenuInfo>() == 40
        && size_of::<MenuItem>() == 80
        && size_of::<MeasureItem>() == 32
        && size_of::<DrawItem>() == 64
);

#[link(name = "user32")]
extern "system" {
    fn CreatePopupMenu() -> Handle;
    fn DestroyMenu(menu: Handle) -> i32;
    fn SetMenuInfo(menu: Handle, info: *const MenuInfo) -> i32;
    fn InsertMenuItemW(menu: Handle, index: u32, by_position: i32, item: *const MenuItem) -> i32;
    fn TrackPopupMenuEx(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        owner: Handle,
        args: *const TrackParams,
    ) -> u32;
    fn ClientToScreen(window: Handle, point: *mut [i32; 2]) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> Handle;
}

#[test]
fn menu_identity_state_and_measurement() {
    #[link(name = "user32")]
    extern "system" {
        fn GetMenuItemInfoW(menu: Handle, index: u32, by_position: i32, item: *mut MenuItem)
            -> i32;
    }
    let choices = ["Automático", "Sensor #7"].map(|label| Choice {
        checked: label == "Automático",
        enabled: label == "Automático",
        label: label.into(),
        next: Default::default(),
    });
    let popup = Popup::new(&choices, 420, 36, 480).unwrap();
    let menu = popup.menu;
    ACTIVE.with(|slot| slot.replace(Some(popup)));
    // SAFETY: the menu is local and never shown. Query real Win32 item metadata
    // and pass a complete MEASUREITEMSTRUCT to our callback.
    unsafe {
        for i in 0..2 {
            let mut item: MenuItem = std::mem::zeroed();
            item.size = size_of::<MenuItem>() as u32;
            item.mask = 0x123;
            assert_ne!(GetMenuItemInfoW(menu, i, 1, &mut item), 0);
            assert_eq!(item.id, i + 1);
            assert_eq!(item.kind & 0x100, 0x100);
            assert_eq!(item.state & 11, if i == 0 { 8 } else { 3 });
            let mut size = MeasureItem {
                kind: ODT_MENU,
                control: 0,
                id: item.id,
                width: 0,
                height: 0,
                data: item.data,
            };
            let address = std::ptr::addr_of_mut!(size) as isize;
            assert_eq!(message(WM_MEASUREITEM, 0, address), Some(1));
            assert_eq!((size.width, size.height), (420, 36));
            size.data = 0; // An unrelated menu with colliding IDs must be ignored.
            assert_eq!(
                message(WM_MEASUREITEM, 0, std::ptr::addr_of_mut!(size) as isize),
                None
            );
        }
    }
    drop(ACTIVE.with(|s| s.take()));
}
