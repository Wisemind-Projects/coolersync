// SPDX-License-Identifier: MPL-2.0
//! Keep the same breakpoints as Layout.cs. Hit testing and drawing use the same rectangles.
use super::{Key, Rect, View};

#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn at(self, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self::new(self.x + x, self.y + y, w, h)
    }
    fn rect(self) -> Rect {
        Rect(self.x, self.y, self.right(), self.bottom())
    }
}

pub(super) struct Layout {
    pub w: i32,
    pub h: i32,
    pub compact: bool,
    pub narrow: bool,
    pub dense: bool,
    pub short: bool,
    pub margin: i32,
    pub header: i32,
    pub logo: i32,
    pub footer: i32,
    pub inset: i32,
    pub pad: i32,
    pub content: Area,
    pub meter: Option<Area>,
    pub wide: bool,
    pub tiles: Option<[Area; 6]>,
    pub fan: Area,
    pub usb: Area,
    pub fans: [Area; 2],
    pub send: Area,
    pub settings: Area,
    pub language: Area,
    pub captions: [Area; 3],
    pub details: Area,
    pub resolve: Area,
    pub selectors: [Area; 6],
    pub export: Area,
    pub startup: Area,
}

impl Layout {
    pub fn new(w: i32, h: i32, panel: bool) -> Self {
        let compact = w < 680;
        let narrow = w < 900;
        let short = h < 540;
        let dense = narrow || h < 620;
        let margin = if compact {
            12
        } else if dense {
            16
        } else {
            20
        };
        let gap = if short || compact { 8 } else { 12 };
        let header = if compact || short { 46 } else { 56 };
        let logo = if compact {
            96
        } else if narrow {
            112
        } else {
            130
        };
        let inset = if compact || short {
            12
        } else if dense {
            16
        } else {
            24
        };
        let footer = if short { 48 } else { 50 };
        let captions =
            std::array::from_fn(|i| Area::new(w - 138 + 46 * i as i32, 0, 46, header - 1));
        let lw = if narrow { 68 } else { 132 };
        let ow = if compact { 36 } else { 148 };
        let language = Area::new(captions[0].x - 16 - lw, header / 2 - 16, lw, 32);
        let settings = Area::new(language.x - 4 - ow, language.y, ow, 32);
        let inner = w - 2 * margin;
        let lower = if short {
            88
        } else if dense {
            96
        } else {
            112
        };
        let lower_top = h - footer - lower;
        let workspace = Area::new(margin, header + gap, inner, lower_top - header - 2 * gap);
        let mut content = workspace;
        let preferred = if dense { 352 } else { 432 };
        if workspace.h >= preferred + gap + 116 {
            content.h = preferred;
        }

        let split = (inner - gap) * 51 / 100;
        let fan = Area::new(margin, lower_top, split, lower);
        let usb = Area::new(fan.right() + gap, lower_top, inner - split - gap, lower);
        let pad = if compact || short {
            8
        } else if dense {
            12
        } else {
            16
        };
        let fw = (split - pad * 2 - 8) / 2;
        let fa = fan.at(pad, 40, fw, lower - 40 - pad);
        let fans = [fa, fan.at(pad + fw + 8, 40, split - pad * 2 - 8 - fw, fa.h)];
        let sw = if narrow { 140 } else { 164 };
        let send = if compact {
            usb.at(pad, 40, usb.w - 2 * pad, fa.h)
        } else {
            usb.at(usb.w - pad - sw, (lower - 44) / 2, sw, 44)
        };
        let dw = if compact { 38 } else { 176 };
        let details = Area::new(w - margin - dw, h - footer / 2 - 18, dw, 36);
        let rw = if narrow { 144 } else { 168 };
        let resolve = Area::new(details.x - 12 - rw, details.y, rw, 36);

        let column = (inner - 2 * inset - 2 * gap) / 2;
        let bh = if short {
            30
        } else if dense {
            36
        } else {
            44
        };
        let top = content.y
            + if short {
                36
            } else if dense {
                46
            } else {
                64
            };
        let bottom = content.bottom() - inset - bh;
        let spacing = (bottom - top - if dense { 12 } else { 20 }) / 3;
        let selectors = std::array::from_fn(|i| {
            Area::new(
                margin + inset + (column + 2 * gap) * (i as i32 % 2),
                top + spacing * (i as i32 / 2) + if dense { 20 } else { 26 },
                column,
                bh,
            )
        });
        let export = Area::new(margin + inset, bottom, if narrow { 144 } else { 180 }, bh);
        let startup = Area::new(
            export.right() + 12,
            bottom,
            if narrow { 192 } else { 228 },
            bh,
        );

        // A tall window retains live graphs even when settings or details are open.
        let mut area = workspace;
        if panel {
            area.y = content.bottom() + gap;
            area.h = workspace.bottom() - area.y;
        }
        let show_tiles = !panel || area.h >= if dense { 304 } else { 348 };
        let portrait = area.h >= 660 && (area.h as f32) > area.w as f32 * 0.62;
        let wide = !show_tiles || narrow || short || portrait;
        let cols = if (narrow || short) && !portrait && (!compact || area.h < 410) {
            3
        } else {
            2
        };
        let rows = 6 / cols;
        let mut meter = area;
        let tiles = show_tiles.then(|| {
            if wide {
                meter.h = 400.min((area.h - rows * gap) * if portrait { 32 } else { 39 } / 100);
            } else {
                meter.w = (area.w - 2 * gap) * 38 / 100;
            }
            let x = if wide { area.x } else { meter.right() + gap };
            let y = if wide { meter.bottom() + gap } else { area.y };
            let tw = area.right() - x + gap;
            let th = area.bottom() - y + gap;
            std::array::from_fn(|i| {
                let (c, r) = (i as i32 % cols, i as i32 / cols);
                let left = x + tw * c / cols;
                let top = y + th * r / rows;
                Area::new(
                    left,
                    top,
                    x + tw * (c + 1) / cols - gap - left,
                    y + th * (r + 1) / rows - gap - top,
                )
            })
        });
        let meter = (meter.h > 0).then_some(meter);
        Self {
            w,
            h,
            compact,
            narrow,
            dense,
            short,
            margin,
            header,
            logo,
            footer,
            inset,
            pad,
            content,
            meter,
            wide,
            tiles,
            fan,
            usb,
            fans,
            send,
            settings,
            language,
            captions,
            details,
            resolve,
            selectors,
            export,
            startup,
        }
    }

    pub fn controls(&self, v: &View) -> Vec<(Key, Rect)> {
        let mut result = Vec::with_capacity(18);
        let mut push = |key, r: Area| result.push((key, r.rect()));
        push(Key::Settings, self.settings);
        push(Key::Language, self.language);
        if v.settings {
            for (i, r) in self.selectors.iter().enumerate() {
                push(Key::Selector(i), *r);
            }
            if v.live {
                push(Key::Export, self.export);
            }
            push(Key::Startup, self.startup);
        }
        for (i, r) in self.fans.iter().enumerate() {
            if v.fan_rpm[i].is_some() {
                push(Key::Fan(i), *r);
            }
        }
        if v.enabled || v.ready {
            push(Key::Send, self.send);
        }
        if v.pending.is_some() {
            push(Key::Resolve, self.resolve);
        }
        push(Key::Details, self.details);
        for (key, r) in [Key::Minimize, Key::Maximize, Key::Hide]
            .into_iter()
            .zip(self.captions)
        {
            push(key, r);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_targets_follow_sensor_and_sender_availability() {
        let mut v = View::default();
        let keys = |v: &View| {
            Layout::new(1040, 704, v.settings || v.details)
                .controls(v)
                .into_iter()
                .map(|(k, _)| k)
                .collect::<Vec<_>>()
        };
        let initial = keys(&v);
        assert!(initial.contains(&Key::Settings));
        for key in [
            Key::Send,
            Key::Fan(0),
            Key::Selector(0),
            Key::Export,
            Key::Resolve,
        ] {
            assert!(!initial.contains(&key));
        }
        v.settings = true;
        v.live = true;
        v.ready = true;
        v.fan_rpm = [Some(1300), None];
        let working = keys(&v);
        for key in [
            Key::Send,
            Key::Fan(0),
            Key::Selector(5),
            Key::Startup,
            Key::Export,
        ] {
            assert!(working.contains(&key));
        }
        assert!(!working.contains(&Key::Fan(1)));
        v.ready = false;
        v.pending = Some(2);
        assert!(keys(&v).contains(&Key::Resolve));
        assert!(!keys(&v).contains(&Key::Send));
        v.enabled = true;
        assert!(keys(&v).contains(&Key::Send)); // Always allow stopping.
    }
    fn contains(a: Area, b: Area) -> bool {
        b.w > 0
            && b.h > 0
            && a.x <= b.x
            && a.y <= b.y
            && a.right() >= b.right()
            && a.bottom() >= b.bottom()
    }
    fn separate(a: Area, b: Area) -> bool {
        a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y
    }
    #[test]
    fn readings_and_buttons_fit_all_reference_sizes() {
        for w in [
            480, 500, 540, 640, 679, 680, 800, 899, 900, 1040, 1080, 1366, 1920,
        ] {
            for h in [480, 516, 540, 619, 620, 704, 900, 936, 1080, 1872] {
                for panel in [false, true] {
                    let l = Layout::new(w, h, panel);
                    let workspace =
                        Area::new(l.margin, l.header, w - 2 * l.margin, l.fan.y - l.header);
                    assert!(contains(l.usb, l.send));
                    assert!(l.fans.iter().all(|&r| contains(l.fan, r)));
                    assert!(l.selectors.iter().all(|&r| contains(l.content, r)));
                    assert!(
                        l.export.y > l.selectors[5].bottom()
                            && l.settings.x >= l.margin + l.logo + 72
                    );
                    if let Some(meter) = l.meter {
                        assert!(
                            contains(workspace, meter) && (!panel || separate(meter, l.content))
                        );
                        if let Some(tiles) = l.tiles {
                            for (i, &t) in tiles.iter().enumerate() {
                                assert!(
                                    contains(workspace, t)
                                        && separate(meter, t)
                                        && (!panel || separate(t, l.content))
                                );
                                assert!(tiles[..i].iter().all(|&other| separate(other, t)));
                            }
                        }
                    } else {
                        assert!(panel && l.tiles.is_none());
                    }
                }
            }
        }
    }
}
