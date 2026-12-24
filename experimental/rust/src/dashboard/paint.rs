// SPDX-License-Identifier: MPL-2.0
//! Owner-drawn dashboard. Keep the hardware worker and session out of painting.
mod art;
mod charts;
mod icons;
mod layout;

use super::{Handle, Key, Rect, View};
use crate::i18n::tr;
use art::{Art, Canvas, Color};
use layout::{Area, Layout};
use std::cell::RefCell;

const INK: Color = 0xf2f4f6;
const DIM: Color = 0xc1c6cc;
const MUTED: Color = 0x9da5af;
const BLUE: Color = 0x008cff;
const ACCENT: Color = 0x52ceff;
const BG: Color = 0x101113;
const PANEL: Color = 0x1b1d20;
const METER: Color = 0x1c1f22;
const RAISED: Color = 0x26292d;
const HOVER: Color = 0x34383e;
const SELECTED: Color = 0x253138;
const BORDER: Color = 0x2e3135;
const TRACK: Color = 0x373b40;
const GREEN: Color = 0x5cdaa8;
const AMBER: Color = 0xffd580;

thread_local! {static ART:RefCell<Option<Art>>=const{RefCell::new(None)};}

pub(super) fn shutdown() {
    ART.with(|slot| {
        slot.borrow_mut().take();
    });
}

pub(super) fn controls(w: i32, h: i32, v: &View) -> Vec<(Key, Rect)> {
    Layout::new(w, h, v.settings || v.details).controls(v)
}

fn with_canvas(dc: Handle, paint: impl FnOnce(&Canvas<'_>)) -> bool {
    ART.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return false;
        };
        if slot.is_none() {
            *slot = Art::new();
        }
        let Some(g) = slot.as_ref().and_then(|a| a.canvas(dc)) else {
            return false;
        };
        paint(&g);
        true
    })
}

pub(super) fn menu_separator(dc: Handle, row: &Rect) -> bool {
    with_canvas(dc, |g| {
        g.fill(Area::new(row.0, row.1, row.2 - row.0, row.3 - row.1), PANEL);
        let y = (row.1 + row.3) / 2;
        g.line(row.0 + 12, y, row.2 - 12, y, BORDER);
    })
}

pub(super) fn menu_row(
    dc: Handle,
    row: &Rect,
    label: &str,
    checked: bool,
    selected: bool,
    enabled: bool,
) -> bool {
    with_canvas(dc, |g| {
        let r = Area::new(row.0, row.1, row.2 - row.0, row.3 - row.1);
        g.fill(r, PANEL);
        if selected && enabled {
            g.rounded(r.at(4, 1, r.w - 8, r.h - 2), 5., SELECTED, None);
        }
        let color = if !enabled {
            MUTED
        } else if checked || selected {
            ACCENT
        } else {
            INK
        };
        g.text(
            label,
            r.at(15, 0, r.w - if checked { 48 } else { 24 }, r.h),
            13,
            color,
            0,
        );
        if checked {
            let (x, y) = ((r.right() - 31) as f32, (r.y + r.h / 2) as f32);
            g.lines(
                &[[x, y], [x + 4., y + 4.], [x + 12., y - 5.]],
                ACCENT,
                2.,
                false,
            );
        }
    })
}

pub(super) fn draw(dc: Handle, w: i32, h: i32, v: &View) {
    with_canvas(dc, |g| {
        g.clear(BG);
        if w < 480 || h < 480 {
            return;
        }
        let layout = Layout::new(w, h, v.settings || v.details);
        let ui = Panel { g, l: &layout, v };
        g.rect([0., 0., (w - 1) as f32, (h - 1) as f32], BORDER, 1.);
        ui.heading();
        if v.settings {
            ui.settings();
        } else if v.details {
            ui.details();
        }
        if let Some(r) = layout.meter {
            ui.meter(r);
        }
        if let Some(tiles) = layout.tiles {
            for (i, r) in tiles.into_iter().enumerate() {
                ui.tile(i, r);
            }
        }
        ui.output();
        ui.footer();
        if let Some(key) = v.focus {
            if let Some((_, Rect(x, y, right, bottom))) =
                layout.controls(v).into_iter().find(|(k, _)| *k == key)
            {
                g.rect(
                    [
                        (x + 3) as f32,
                        (y + 3) as f32,
                        (right - x - 7) as f32,
                        (bottom - y - 7) as f32,
                    ],
                    INK,
                    1.,
                );
            }
        }
    });
}

struct Panel<'a> {
    g: &'a Canvas<'a>,
    l: &'a Layout,
    v: &'a View,
}

impl Panel<'_> {
    fn t<'a>(&self, s: &'a str) -> &'a str {
        tr(s, self.v.pt)
    }
    fn hot(&self, key: Key) -> bool {
        self.v.hover == Some(key)
    }
    fn card(&self, r: Area) {
        self.g.rounded(r, 12., PANEL, Some(BORDER));
    }
    fn label(&self, s: &str, r: Area, px: i32, c: Color, align: usize) {
        self.g.text(self.t(s), r, px, c, align);
    }
    fn chevron(&self, x: i32, y: i32, up: bool, c: Color) {
        let (x, y) = (x as f32, y as f32);
        let d = if up { -1. } else { 1. };
        self.g.lines(
            &[[x - 5., y - 2. * d], [x, y + 3. * d], [x + 5., y - 2. * d]],
            c,
            1.5,
            false,
        );
    }
    fn heading(&self) {
        let (g, l, v) = (self.g, self.l, self.v);
        let cy = l.header / 2;
        let logo_h = (l.logo as f32 * 280. / 1300.).round() as i32;
        g.logo(Area::new(
            l.margin - 2,
            (l.header - logo_h) / 2,
            l.logo,
            logo_h,
        ));
        let divider = l.margin + l.logo + 16;
        g.line(divider, cy - 9, divider, cy + 9, BORDER);
        let (status, color) = if !v.live {
            ("Waiting", MUTED)
        } else if v.values.contains(&None) {
            ("Partial", AMBER)
        } else {
            ("Live", GREEN)
        };
        g.dot((divider + 18) as f32, cy as f32, 3.5, color);
        let available = l.settings.x - divider - 32;
        if available >= 45 {
            self.label(
                status,
                Area::new(divider + 28, cy - 15, 86.min(available), 30),
                13,
                DIM,
                0,
            );
        }
        g.line(
            l.captions[0].x - 8,
            cy - 9,
            l.captions[0].x - 8,
            cy + 9,
            BORDER,
        );
        g.line(0, l.header, l.w - 1, l.header, BORDER);

        let r = l.settings;
        if v.settings || self.hot(Key::Settings) {
            g.rounded(r, 6., if v.settings { RAISED } else { HOVER }, None);
        }
        let xc = (r.x + if l.compact { 18 } else { 17 }) as f32;
        let yc = cy as f32;
        if v.settings {
            g.lines(&[[xc - 7., yc], [xc + 7., yc]], ACCENT, 1.5, false);
            g.lines(
                &[[xc - 1., yc - 6.], [xc - 7., yc], [xc - 1., yc + 6.]],
                ACCENT,
                1.5,
                false,
            );
        } else {
            g.circle([xc - 6., yc - 6., 12., 12.], DIM, 1.35);
            g.circle([xc - 2., yc - 2., 4., 4.], DIM, 1.35);
            for i in 0..8 {
                let (dy, dx) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                g.lines(
                    &[[xc + 6. * dx, yc + 6. * dy], [xc + 8. * dx, yc + 8. * dy]],
                    DIM,
                    2.,
                    false,
                );
            }
        }
        if !l.compact {
            self.label(
                if v.settings { "Dashboard" } else { "Settings" },
                r.at(34, 0, r.w - 36, 32),
                13,
                if v.settings { ACCENT } else { DIM },
                0,
            );
        }
        let r = l.language;
        if self.hot(Key::Language) {
            g.rounded(r, 6., HOVER, None);
        }
        if l.narrow {
            g.text(
                if v.pt { "PT" } else { "EN" },
                r.at(10, 0, 30, 32),
                12,
                INK,
                0,
            );
        } else {
            for inset in [0, 4] {
                g.circle(
                    [
                        (r.x + 9 + inset) as f32,
                        (r.y + 9) as f32,
                        (14 - 2 * inset) as f32,
                        14.,
                    ],
                    DIM,
                    1.2,
                );
            }
            g.line(r.x + 9, cy, r.x + 23, cy, DIM);
            g.text(
                if v.pt { "Português" } else { "English" },
                r.at(31, 0, r.w - 49, 32),
                13,
                DIM,
                0,
            );
        }
        self.chevron(r.right() - 14, cy, false, DIM);
        for (key, r) in [Key::Minimize, Key::Maximize, Key::Hide]
            .into_iter()
            .zip(l.captions)
        {
            if self.hot(key) {
                g.fill(r, if key == Key::Hide { 0xc42b1c } else { HOVER });
            }
            let (x, y) = ((r.x + 23) as f32, cy as f32);
            if key == Key::Minimize {
                g.line(r.x + 18, cy, r.x + 28, cy, INK);
            } else if key == Key::Hide {
                g.line(r.x + 18, cy - 5, r.x + 28, cy + 5, INK);
                g.line(r.x + 18, cy + 5, r.x + 28, cy - 5, INK);
            } else if v.maximized {
                g.rect([x - 5., y - 3., 8., 8.], INK, 1.);
                g.lines(
                    &[
                        [x - 3., y - 4.],
                        [x - 3., y - 5.],
                        [x + 5., y - 5.],
                        [x + 5., y + 3.],
                        [x + 4., y + 3.],
                    ],
                    INK,
                    1.,
                    false,
                );
            } else {
                g.rect([x - 5., y - 5., 10., 10.], INK, 1.);
            }
        }
    }

    fn settings(&self) {
        let (g, l, v) = (self.g, self.l, self.v);
        self.card(l.content);
        let r = l.content.at(
            l.inset,
            0,
            l.content.w - 2 * l.inset,
            if l.short {
                36
            } else if l.dense {
                46
            } else {
                64
            },
        );
        self.label("Sensor settings", r, if l.dense { 19 } else { 22 }, INK, 0);
        if !l.compact {
            let (text, color) = if v.pending.is_some() {
                ("Review highlighted sources", AMBER)
            } else {
                ("Changes apply immediately", DIM)
            };
            self.label(
                text,
                r.at(r.w / 2, 0, r.w / 2, r.h),
                if l.dense { 12 } else { 13 },
                color,
                2,
            );
        }
        let fields = [
            "Graphics card",
            "CPU temperature source",
            "Motherboard temperature",
            "Fan or pump",
            "Polling interval",
            "Send at launch",
        ];
        for (i, b) in l.selectors.iter().copied().enumerate() {
            let warn = v.needs_choice.get(i) == Some(&true);
            let hot = self.hot(Key::Selector(i));
            let title = b.at(0, if l.dense { -20 } else { -26 }, b.w, 20);
            self.label(
                fields[i],
                title,
                if l.dense { 12 } else { 14 },
                if warn { AMBER } else { DIM },
                0,
            );
            if warn && !l.compact {
                self.label(
                    "Selection needed",
                    title,
                    if l.dense { 11 } else { 12 },
                    AMBER,
                    2,
                );
            }
            g.rounded(
                b,
                8.,
                if hot { HOVER } else { RAISED },
                Some(if warn {
                    AMBER
                } else if hot {
                    ACCENT
                } else {
                    BORDER
                }),
            );
            let mut text = v.current[i].as_str();
            if l.compact {
                if let Some((_, value)) = text.split_once("  ·  ") {
                    text = value;
                }
            }
            let (pad, reserve, px) = if l.compact { (9, 38, 12) } else { (14, 52, 14) };
            g.text(text, b.at(pad, 0, b.w - reserve, b.h), px, INK, 0);
            self.chevron(
                b.right() - 22,
                b.y + b.h / 2,
                false,
                if warn { AMBER } else { DIM },
            );
        }
        let line = l.export.y - if l.dense { 8 } else { 12 };
        g.line(r.x, line, r.right(), line, BORDER);
        for (key, label, b) in [
            (Key::Export, "Export report", l.export),
            (Key::Startup, "Windows startup apps", l.startup),
        ] {
            let hot = self.hot(key);
            g.rounded(
                b,
                8.,
                if hot { HOVER } else { RAISED },
                Some(if hot { MUTED } else { TRACK }),
            );
            self.label(
                label,
                b,
                if l.narrow { 12 } else { 14 },
                if key == Key::Export && !v.live {
                    MUTED
                } else {
                    INK
                },
                1,
            );
        }
        if v.live {
            let mut status = format!("{}/8", v.values.iter().flatten().count());
            if !l.compact {
                status.push_str(&format!(
                    " {}   •   {}",
                    self.t("readings"),
                    v.display_state
                ));
            }
            let x = l.startup.right() + 8;
            g.text(
                &status,
                Area::new(x, l.export.y, r.right() - x, l.export.h),
                if l.narrow { 11 } else { 13 },
                if v.pending.is_some() { AMBER } else { MUTED },
                2,
            );
        }
    }

    fn details(&self) {
        let (g, l, v) = (self.g, self.l, self.v);
        self.card(l.content);
        let (header, foot, size, small) = if l.compact {
            (44, 78, 12, 11)
        } else if l.dense {
            (44, 66, 12, 11)
        } else {
            (60, 84, 14, 13)
        };
        let r = l.content.at(l.inset, 0, l.content.w - 2 * l.inset, header);
        self.label(
            "Technical details",
            r,
            if l.dense { 19 } else { 22 },
            INK,
            0,
        );
        let split = if l.compact {
            168.min(r.w * 2 / 5)
        } else {
            240.min(r.w / 3)
        };
        let available = l.content.h - header - foot;
        let rows = [
            ("Processor", &v.processor),
            ("Graphics card", &v.graphics),
            ("Motherboard", &v.motherboard),
            ("Sensor status", &v.sensor_status),
            ("Display interface", &v.display),
            ("Latest display packet", &v.frame),
            ("Last update sent", &v.last_sent),
        ];
        for (i, (label, value)) in rows.into_iter().enumerate() {
            let k = i as i32;
            let y = r.bottom() + k * available / 7;
            let height = (k + 1) * available / 7 - k * available / 7;
            g.line(r.x, y, r.right(), y, BORDER);
            self.label(label, Area::new(r.x, y, split - 8, height), size, DIM, 0);
            let text = if value.is_empty() {
                self.t(if i == 6 {
                    "None this session"
                } else {
                    "Unavailable"
                })
            } else {
                value
            };
            g.text(
                text,
                Area::new(r.x + split, y, r.w - split, height),
                size,
                if i == 5 { ACCENT } else { INK },
                0,
            );
        }
        let y = l.content.bottom() - foot;
        g.line(r.x, y, r.right(), y, BORDER);
        let m = if l.compact { 34 } else { foot / 4 };
        self.label(
            "For Husky water coolers with an AA88:8666 USB display.",
            Area::new(r.x, y + 4, r.w, foot / 4),
            small,
            ACCENT,
            0,
        );
        self.label(
            "CoolerSync is an unofficial project, independent of and not sponsored or approved by Husky or KaBuM!",
            Area::new(r.x, y + 4 + foot / 4, r.w, m),
            small,
            DIM,
            3,
        );
        self.label(
            "All trademarks belong to their respective owners.",
            Area::new(r.x, y + 4 + foot / 4 + m, r.w, foot / 4),
            small,
            MUTED,
            0,
        );
    }

    fn output(&self) {
        let (g, l, v) = (self.g, self.l, self.v);
        self.card(l.fan);
        self.card(l.usb);
        self.glyph("fan", l.fan.x + l.pad, l.fan.y + 10, 0.83, MUTED);
        self.label(
            "Fan speed source",
            l.fan.at(l.pad + 28, 0, l.fan.w - 60, 40),
            15,
            DIM,
            0,
        );
        for (i, r) in l.fans.into_iter().enumerate() {
            let active = v.channel == i;
            let fill = if self.hot(Key::Fan(i)) {
                HOVER
            } else if active {
                SELECTED
            } else {
                RAISED
            };
            g.rounded(r, 7., fill, Some(if active { 0x346a82 } else { TRACK }));
            let y = r.y + if r.w < 195 { 13 } else { r.h / 2 };
            g.circle(
                [(r.x + 10) as f32, (y - 6) as f32, 12., 12.],
                if active { ACCENT } else { MUTED },
                1.4,
            );
            if active {
                g.dot((r.x + 16) as f32, y as f32, 3., ACCENT);
            }
            let name = if v.fan_names[i].is_empty() {
                "—"
            } else {
                &v.fan_names[i]
            };
            let color = if active { INK } else { DIM };
            let rpm = v.fan_rpm[i].map_or_else(|| "—".to_owned(), |x| x.to_string());
            if r.w < 195 {
                g.text(name, r.at(30, 2, r.w - 36, 21), 11, color, 0);
                g.text(
                    &format!("{rpm} RPM"),
                    r.at(30, 20, r.w - 34, r.h - 21),
                    12,
                    if active { ACCENT } else { INK },
                    0,
                );
            } else {
                g.text(name, r.at(32, 0, r.w - 132, r.h), 14, color, 0);
                g.text(
                    &rpm,
                    r.at(r.w - 102, 0, 57, r.h),
                    if rpm.len() > 4 { -18 } else { -21 },
                    INK,
                    2,
                );
                g.text("RPM", r.at(r.w - 40, 4, 38, r.h - 4), 11, MUTED, 0);
            }
        }
        let dot = if v.active {
            GREEN
        } else if !v.note.is_empty() || v.pending.is_some() {
            AMBER
        } else if v.enabled {
            ACCENT
        } else {
            MUTED
        };
        let x = l.usb.x + l.pad;
        let cy = l.usb.y + l.usb.h / 2;
        if l.compact {
            self.glyph("monitor", x, l.usb.y + 11, 0.77, MUTED);
            g.text("USB", l.usb.at(l.pad + 24, 0, 40, 40), 12, INK, 0);
            g.dot((x + 66) as f32, (l.usb.y + 20) as f32, 3., dot);
            g.text(
                &v.status,
                l.usb.at(l.pad + 76, 0, l.usb.w - 76 - 2 * l.pad, 40),
                11,
                DIM,
                0,
            );
        } else {
            self.glyph("monitor", x, cy - 24, 0.83, MUTED);
            self.label(
                "USB display",
                Area::new(x + 28, cy - 30, l.send.x - x - 32, 32),
                if l.narrow { 13 } else { 16 },
                INK,
                0,
            );
            g.dot((x + 5) as f32, (cy + 16) as f32, 3.5, dot);
            g.text(
                &v.status,
                Area::new(x + 17, cy + 1, l.send.x - x - 20, 30),
                if l.narrow { 11 } else { 14 },
                DIM,
                0,
            );
        }
        let b = l.send;
        let hot = self.hot(Key::Send);
        let color = if v.enabled {
            INK
        } else if v.ready {
            BG
        } else {
            MUTED
        };
        if v.ready && !v.enabled {
            g.rounded(b, 7., if hot { 0x76d9ff } else { ACCENT }, None);
        } else {
            g.rounded(b, 7., if hot { HOVER } else { RAISED }, Some(TRACK));
        }
        let label = self.t(if v.enabled {
            "Stop sending"
        } else {
            "Start sending"
        });
        let px = if l.narrow { 13 } else { 15 };
        let x = b.x as f32 + (b.w as f32 - g.width(label, px) - 23.) / 2.;
        let y = (b.y + b.h / 2) as f32;
        if v.enabled {
            g.rounded_f([x, y - 6., 12., 12.], 2., ACCENT, None);
        } else {
            g.triangle([[x, y - 7.], [x, y + 7.], [x + 11., y]], color);
        }
        g.text_f(
            label,
            [x + 22., b.y as f32, b.right() as f32 - x - 22., b.h as f32],
            px,
            color,
            0,
        );
    }

    fn footer(&self) {
        let (g, l, v) = (self.g, self.l, self.v);
        let r = l.details;
        let hot = self.hot(Key::Details);
        if hot {
            g.rounded(r, 8., PANEL, None);
        }
        if l.compact {
            if v.details {
                self.chevron(r.x + 19, r.y + 18, false, ACCENT);
            } else {
                self.glyph("info", r.x + 9, r.y + 8, 0.84, ACCENT);
            }
        } else {
            self.label(
                if v.details {
                    "Back to dashboard"
                } else {
                    "Technical details"
                },
                r.at(0, 0, 148, 36),
                13,
                if hot { INK } else { DIM },
                2,
            );
            self.chevron(r.x + 164, r.y + 18, !v.details, DIM);
        }
        let end = if v.pending.is_some() {
            let b = l.resolve;
            g.rounded(
                b,
                8.,
                if self.hot(Key::Resolve) {
                    HOVER
                } else {
                    SELECTED
                },
                Some(ACCENT),
            );
            self.label(
                "Choose source",
                b.at(1, 0, b.w - 23, 36),
                if l.narrow { 12 } else { 13 },
                ACCENT,
                1,
            );
            let (x, y) = ((b.right() - 19) as f32, (b.y + 18) as f32);
            g.lines(
                &[[x - 5., y - 5.], [x, y], [x - 5., y + 5.]],
                ACCENT,
                1.5,
                false,
            );
            b.x
        } else {
            r.x
        };
        let (x, y) = (l.margin, l.h - l.footer / 2);
        if !v.note.is_empty() || v.settings {
            let warn = !v.note.is_empty();
            self.glyph("info", x, y - 9, 0.75, if warn { AMBER } else { MUTED });
            let text = if warn {
                &v.note
            } else {
                self.t("Sensor choices are saved for your Windows account.")
            };
            g.text(
                text,
                Area::new(x + 26, y - 23, end - x - 34, 46),
                if l.narrow && warn { 11 } else { 12 },
                if warn { AMBER } else { DIM },
                3,
            );
        } else {
            self.glyph("cpu", x, y - 9, 0.75, MUTED);
            let state = if v.live {
                format!(
                    "{}/8 {}",
                    v.values.iter().flatten().count(),
                    self.t("readings")
                )
            } else {
                self.t("Reading sensors…").to_string()
            };
            g.text(&state, Area::new(x + 26, y - 16, 138, 32), 12, DIM, 0);
            if v.live {
                g.line(x + 122, y - 8, x + 122, y + 8, BORDER);
                self.glyph("monitor", x + 142, y - 9, 0.75, MUTED);
                g.text(
                    &v.display,
                    Area::new(x + 170, y - 16, end - x - 184, 32),
                    12,
                    MUTED,
                    0,
                );
            }
        }
    }
}
