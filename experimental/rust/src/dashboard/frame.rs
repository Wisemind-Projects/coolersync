// SPDX-License-Identifier: MPL-2.0
//! Borderless client area with the Windows system menu, snapping, resizing and
//! keyboard navigation. Application state and hardware never enter the callback.
use super::*;

#[repr(C)]
#[derive(Default)]
pub(super) struct Point {
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
#[derive(Default)]
struct MonitorInfo {
    size: u32,
    area: Rect,
    work: Rect,
    flags: u32,
}
#[repr(C)]
struct Tracking {
    size: u32,
    flags: u32,
    hwnd: Handle,
    timeout: u32,
}

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(point: *mut Point) -> i32;
    fn MonitorFromPoint(point: Point, flags: u32) -> Handle;
    fn MonitorFromRect(rect: *const Rect, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn ScreenToClient(hwnd: Handle, point: *mut [i32; 2]) -> i32;
    pub(super) fn IsZoomed(hwnd: Handle) -> i32;
    fn TrackMouseEvent(data: *mut Tracking) -> i32;
    fn GetKeyState(key: i32) -> i16;
    fn SetCapture(hwnd: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
}

fn area(monitor: Handle) -> Option<Rect> {
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is allocated for the entire query.
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then_some(info.work)
}
pub(super) fn area_for_rect(rect: &Rect) -> Option<Rect> {
    // SAFETY: rect is borrowed for this synchronous lookup.
    area(unsafe { MonitorFromRect(rect, 2) })
}
pub(super) fn work_area() -> Rect {
    let mut p = Point::default();
    // SAFETY: pass cursor coordinates by value to choose the nearest screen.
    unsafe {
        GetCursorPos(&mut p);
        area(MonitorFromPoint(p, 2)).unwrap_or(Rect(0, 0, 1064, 728))
    }
}

fn keys(hwnd: Handle) -> Vec<(Key, Rect)> {
    let (w, h) = dimensions(hwnd);
    if w < 480 || h < 480 {
        return vec![];
    }
    VIEW.with(|v| paint::controls(w, h, &v.borrow()))
}
pub(super) fn bounds(hwnd: Handle, key: Key) -> Option<Rect> {
    keys(hwnd)
        .into_iter()
        .find_map(|(k, r)| (key == k).then_some(r))
}
fn point(l: isize) -> [i32; 2] {
    [l as i16 as i32, (l >> 16) as i16 as i32]
}
pub(super) fn target(hwnd: Handle, l: isize) -> Option<(Key, Rect)> {
    at(hwnd, point(l))
}
fn hit(hwnd: Handle, p: [i32; 2]) -> Option<Key> {
    at(hwnd, p).map(|(key, _)| key)
}
fn at(hwnd: Handle, [x, y]: [i32; 2]) -> Option<(Key, Rect)> {
    keys(hwnd)
        .into_iter()
        .find(|(_, r)| (r.0..r.2).contains(&x) && (r.1..r.3).contains(&y))
}
pub(super) fn focus(hwnd: Handle, next: Option<Key>) {
    VIEW.with(|v| v.borrow_mut().focus = next);
    repaint(hwnd);
}
fn hover(hwnd: Handle, key: Option<Key>) {
    let changed = VIEW.with(|v| {
        let mut v = v.borrow_mut();
        if v.hover == key {
            return false;
        }
        v.hover = key;
        true
    });
    if changed {
        repaint(hwnd);
    }
}
thread_local! {static DOWN:Cell<Option<Key>>=const {Cell::new(None)};}

pub(super) enum Input {
    Activate(Key),
    Back,
}
pub(super) fn input(msg: &Message) -> Option<Input> {
    let hwnd = msg.window;
    match msg.id {
        0x0201 => {
            let key = hit(hwnd, point(msg.lparam));
            focus(hwnd, None);
            DOWN.set(key);
            // SAFETY: the mouse is captured only during this window's own press.
            if key.is_some() {
                unsafe {
                    SetCapture(hwnd);
                }
            }
        }
        0x0202 => {
            let pressed = DOWN.take()?;
            unsafe {
                ReleaseCapture();
            }
            if hit(hwnd, point(msg.lparam)) == Some(pressed) {
                return Some(Input::Activate(pressed));
            }
        }
        0x0100 if msg.lparam & (1 << 30) == 0 || msg.wparam == 9 => match msg.wparam {
            27 => return Some(Input::Back),
            9 => {
                let items = keys(hwnd);
                let n = items.len();
                if n == 0 {
                    return None;
                }
                let current = VIEW.with(|v| v.borrow().focus);
                let index = items.iter().position(|(k, _)| Some(*k) == current);
                let next = if unsafe { GetKeyState(16) } < 0 {
                    (index.unwrap_or(0) + n - 1) % n
                } else {
                    index.map_or(0, |i| (i + 1) % n)
                };
                focus(hwnd, Some(items[next].0));
            }
            13 | 32 | 40 | 115 => {
                let key = VIEW.with(|v| v.borrow().focus)?;
                if matches!(msg.wparam, 13 | 32) || matches!(key, Key::Selector(_) | Key::Language)
                {
                    return Some(Input::Activate(key));
                }
            }
            _ => (),
        },
        _ => (),
    }
    None
}

fn test_frame(w: i32, h: i32, [x, y]: [i32; 2], zoom: bool, key: Option<Key>) -> isize {
    if !zoom {
        let (left, right) = (x < 7, x >= w - 7);
        if y < 7 {
            return if left {
                13
            } else if right {
                14
            } else {
                12
            };
        }
        if y >= h - 7 {
            return if left {
                16
            } else if right {
                17
            } else {
                15
            };
        }
        if left {
            return 10;
        }
        if right {
            return 11;
        }
    }
    if key == Some(Key::Maximize) {
        return 9;
    }
    if key.is_none() && y < if w < 680 || h < 540 { 46 } else { 56 } {
        return 2;
    }
    1
}

// SAFETY: called synchronously by the owner window procedure. lParam belongs
// to Windows for WM_NCCALCSIZE and WM_GETMINMAXINFO.
pub(super) unsafe fn message(hwnd: Handle, msg: u32, w: usize, l: isize) -> Option<isize> {
    match msg {
        0x24 if l != 0 => {
            // MINMAXINFO is five consecutive POINTs. Preserve system maximized limits.
            let sizes = &mut *(l as *mut [[i32; 2]; 5]);
            sizes[3] = [480, 480];
            Some(0)
        }
        0x83 => {
            if l != 0 && IsZoomed(hwnd) != 0 {
                // Both NCCALCSIZE_PARAMS and a standalone RECT begin with a RECT.
                let r = &mut *(l as *mut Rect);
                if let Some(work) = area_for_rect(r) {
                    if r.0 <= work.0 && r.1 <= work.1 && r.2 >= work.2 && r.3 >= work.3 {
                        *r = work;
                    }
                }
            }
            Some(0)
        }
        0x85 | 0xae | 0xaf => Some(0),
        0x86 => Some(1),
        0x84 => {
            let mut p = point(l);
            ScreenToClient(hwnd, &mut p);
            let (width, height) = dimensions(hwnd);
            Some(test_frame(
                width,
                height,
                p,
                IsZoomed(hwnd) != 0,
                hit(hwnd, p),
            ))
        }
        0x05 => {
            let zoom = IsZoomed(hwnd) != 0;
            VIEW.with(|v| v.borrow_mut().maximized = zoom);
            repaint(hwnd);
            None
        }
        0x0215 => {
            DOWN.set(None);
            None
        }
        0x0200 | 0xa0 => {
            let nc = msg == 0xa0;
            let key = if nc {
                (w == 9).then_some(Key::Maximize)
            } else {
                hit(hwnd, point(l))
            };
            hover(hwnd, key);
            let mut data = Tracking {
                size: std::mem::size_of::<Tracking>() as u32,
                flags: if nc { 0x12 } else { 2 },
                hwnd,
                timeout: 0,
            };
            TrackMouseEvent(&mut data);
            None
        }
        0x02a3 | 0x02a2 => {
            hover(hwnd, None);
            None
        }
        _ => None,
    }
}

#[test]
fn window_edges_drag_and_maximize() {
    for (p, hit) in [
        ([3, 3], 13),
        ([1038, 702], 17),
        ([32, 20], 2),
        ([500, 500], 1),
    ] {
        assert_eq!(test_frame(1040, 704, p, false, None), hit);
    }
    assert_eq!(
        test_frame(1040, 704, [960, 20], false, Some(Key::Maximize)),
        9
    );
    assert_eq!(
        test_frame(1040, 704, [630, 20], false, Some(Key::Settings)),
        1
    );
    assert_eq!(test_frame(1040, 704, [2, 500], true, None), 1);
}
