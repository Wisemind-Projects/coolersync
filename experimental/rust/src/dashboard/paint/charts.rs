// SPDX-License-Identifier: MPL-2.0
//! Live graphs use elapsed time rather than sample count. Missing values and
//! pauses longer than four seconds break a trace rather than interpolating it.
use super::{art::Point, Area, Panel, ACCENT, AMBER, BLUE, BORDER, DIM, INK, METER, MUTED, TRACK};

// Index in the USB value array, glyph, caption, unit.
const TILES: [(usize, &str, &str, &str); 6] = [
    (2, "cpu", "CPU usage", "%"),
    (7, "bolt", "CPU power", "W"),
    (1, "gpu", "GPU temperature", "°C"),
    (5, "pulse", "GPU usage", "%"),
    (4, "board", "Motherboard", "°C"),
    (3, "ram", "Memory usage", "%"),
];

fn number(value: Option<u32>) -> String {
    value.map_or_else(|| "—".to_owned(), |n| n.to_string())
}

impl Panel<'_> {
    fn range(&self, index: usize) -> Option<(u32, u32)> {
        self.v
            .history
            .iter()
            .filter_map(|(_, values)| values[index])
            .map(|n| (n, n))
            .reduce(|(lo, hi), (n, _)| (lo.min(n), hi.max(n)))
    }

    fn stroke(&self, points: &mut Vec<Point>, r: Area, large: bool) {
        let n = points.len();
        if n < 2 {
            return;
        }
        let first = points[0][0];
        let last = points[n - 1][0];
        points.extend([[last, r.bottom() as f32], [first, r.bottom() as f32]]);
        self.g.gradient(points, r.y as f32, r.bottom() as f32);
        points.truncate(n);
        let (color, width) = if large { (ACCENT, 2.) } else { (0x2abaff, 1.6) };
        self.g.lines(points, color, width, false);
    }

    fn chart(&self, index: usize, r: Area) {
        if !self.v.live || r.h < 1 || r.w < 1 {
            return;
        }
        let Some((lo, hi)) = self.range(index) else {
            return;
        };
        let large = index == 0;
        let (mid, spread) = if matches!(index, 2 | 3 | 5) {
            (50., 100.)
        } else {
            (
                (lo as f32 + hi as f32) / 2.,
                (hi as f32 - lo as f32 + 4.).max(if large { 10. } else { 8. }),
            )
        };
        let mut points = Vec::with_capacity(self.v.history.len() + 2);
        let mut previous = 0.;
        for &(age, values) in &self.v.history {
            let n = values[index];
            if n.is_none() || previous - age > 4. {
                self.stroke(&mut points, r, large);
                points.clear();
            }
            previous = age;
            if let Some(value) = n {
                let x = r.right() as f32 - age.clamp(0., 60.) * r.w as f32 / 60.;
                let y = r.y as f32 + r.h as f32 * (0.5 - (value as f32 - mid) / spread);
                points.push([x, y]);
            }
        }
        self.stroke(&mut points, r, large);
        if let Some(&[x, y]) = points.last() {
            self.g.dot(x, y, if large { 3. } else { 2.5 }, ACCENT);
        }
    }

    fn scale(&self, cx: i32, cy: i32, radius: i32) {
        let g = self.g;
        let value = self.v.values[0];
        let fraction = value.map_or(0., |n| n.min(100) as f32 / 100.);
        let (x, y, r) = (cx as f32, cy as f32, radius as f32);
        let thick = (radius / 14).clamp(6, 14);
        g.dial([x - r, y - r, 2. * r, 2. * r], thick as f32, fraction);
        let ticks = match radius {
            ..48 => 10,
            48..72 => 30,
            72..120 => 60,
            _ => 100,
        };
        for i in 0..=ticks {
            let (dy, dx) = (138. + 264. * i as f32 / ticks as f32)
                .to_radians()
                .sin_cos();
            let major = i % (ticks / 10) == 0;
            let outer = (radius - thick / 2 - if radius < 48 { 3 } else { 6 }) as f32;
            let inner = outer
                - if radius < 48 {
                    3
                } else if major {
                    thick
                } else {
                    thick / 2
                } as f32;
            let color = if value.is_some() && i as f32 <= ticks as f32 * fraction {
                ACCENT
            } else {
                0x616970
            };
            g.lines(
                &[
                    [x + inner * dx, y + inner * dy],
                    [x + outer * dx, y + outer * dy],
                ],
                color,
                if major { 1.7 } else { 1. },
                false,
            );
        }
        if fraction > 0. {
            let angle = (138. + 264. * fraction).to_radians();
            let (px, py) = (x + r * angle.cos(), y + r * angle.sin());
            let (dy, dx) = (angle + 0.22).sin_cos();
            let d = thick as f32 * 0.96;
            let ends = [[px - dx * d, py - dy * d], [px + dx * d, py + dy * d]];
            g.lines(&ends, METER, thick as f32 * 0.78, false);
            g.lines(&ends, INK, (thick as f32 * 0.36).max(2.), false);
        }
        let text = number(value);
        let size = 112.min(
            (r * if text.chars().count() >= 3 {
                0.52
            } else {
                0.65
            }) as i32,
        );
        let unit = 12.max(size * 33 / 100);
        let width = g.width(&text, -size);
        let uw = g.width("°C", -unit);
        let gap = if radius < 56 { 2. } else { 4. };
        let left = x - width / 2. - if self.l.wide { (uw + gap) * 0.5 } else { 0. };
        let s = size as f32;
        g.text_f(
            "CPU",
            [
                x - 66.,
                y - s * if radius < 48 { 0.87 } else { 0.92 },
                132.,
                (s * 0.39).max(14.),
            ],
            (size / 4).clamp(11, 18),
            DIM,
            1,
        );
        g.text_f(
            &text,
            [left, y - s * 0.60, width + 4., s * 1.34],
            -size,
            INK,
            0,
        );
        g.text_f(
            "°C",
            [left + width + gap, y - s * 0.44, uw + 4., unit as f32 * 1.4],
            -unit,
            DIM,
            0,
        );
        if !self.l.wide {
            for (sign, caption) in [(-1., "0°"), (1., "100°")] {
                g.text_f(
                    caption,
                    [x + sign * r * 0.79 - 32., y + r * 0.74, 64., 20.],
                    12,
                    MUTED,
                    1,
                );
            }
        }
    }

    pub(super) fn meter(&self, r: Area) {
        let (g, l, v) = (self.g, self.l, self.v);
        g.rounded(r, 12., METER, Some(BORDER));
        let dial = if l.wide {
            (r.w * 2 / 5).min(r.h + 48)
        } else {
            r.w
        };
        let pad = if r.h > 200 { 28 } else { 12 };
        let radius = if l.wide {
            dial.min(r.h) / 2 - pad
        } else {
            ((r.w - 68) / 2).min((r.h - 156) / 2)
        };
        let cx = r.x + dial / 2;
        let cy = r.y + if l.wide { r.h / 2 + 4 } else { radius + 24 };
        self.scale(cx, cy, radius);

        let left = r.x + if l.wide { dial + 8 } else { l.inset };
        let right = r.right() - l.inset;
        let y = if l.wide {
            r.y + if r.h > 200 { l.inset } else { 8 }
        } else {
            cy + (radius as f32 * 0.84) as i32 + 8
        };
        let model = if !v.live {
            self.t("Reading sensors…").to_owned()
        } else if v.processor.is_empty() {
            self.t("Unavailable").to_owned()
        } else {
            v.processor.replace("(R)", "").replace("(TM)", "")
        };
        let mut font = if l.wide && r.h > 240 {
            16
        } else if l.narrow {
            13
        } else {
            15
        };
        while font > 11 && g.width(model.trim(), font) > (right - left - 6) as f32 {
            font -= 1;
        }
        g.text(
            model.trim(),
            Area::new(left, y, right - left, 24),
            font,
            DIM,
            if l.wide { 0 } else { 1 },
        );
        let top = y + 32;
        let bottom = r.bottom() - 16;
        g.line(left, top, right, top, BORDER);
        self.label(
            "Last 60 seconds",
            Area::new(left, top + 4, 132, 24),
            13,
            DIM,
            0,
        );
        let range = match self.range(0) {
            Some((lo, hi)) if v.live && v.pt => format!("Mín {lo}°    Máx {hi}°"),
            Some((lo, hi)) if v.live => format!("Min {lo}°    Max {hi}°"),
            _ => "—".into(),
        };
        g.text(&range, Area::new(right - 164, top + 4, 164, 24), 13, DIM, 2);
        g.line(left, bottom, right, bottom, BORDER);
        self.chart(
            0,
            Area::new(
                left + 2,
                top + 34,
                right - left - 4,
                10.max(bottom - top - 35),
            ),
        );
    }

    pub(super) fn tile(&self, i: usize, r: Area) {
        let (index, id, label, unit) = TILES[i];
        let (g, l, v) = (self.g, self.l, self.v);
        self.card(r);
        let pad = if l.dense { 12 } else { 20 };
        let x = r.x + pad;
        let y = r.y + pad - 2;
        let right = r.right() - pad;
        let label_size = if l.compact {
            12
        } else if l.dense {
            13
        } else {
            15
        };
        let icon = g.width(self.t(label), label_size) + 32. <= (right - x) as f32;
        if icon {
            self.glyph(id, x, y + 1, if l.dense { 0.75 } else { 0.83 }, MUTED);
        }
        let left = x + if icon { 28 } else { 0 };
        self.label(
            label,
            Area::new(left, y - 2, right - left + 3, 24),
            label_size,
            DIM,
            0,
        );
        if index == 4 && v.needs_choice[2] {
            self.label(
                "Selection needed",
                Area::new(x, y + 24, right - x, r.bottom() - y - 30),
                if l.dense { 13 } else { 15 },
                AMBER,
                0,
            );
            return;
        }
        let n = v.values[index];
        let text = match (index, n, v.watts) {
            (7, Some(_), Some(power)) if v.pt => format!("{power:.1}").replace('.', ","),
            (7, Some(_), Some(power)) => format!("{power:.1}"),
            _ => number(n),
        };
        let percent = unit == "%";
        let top = y + 22;
        let bottom = r.bottom() - pad - 6;
        let tall = r.h >= 210;
        let h = if tall { 80 } else { bottom - top };
        let max = if text.len() > 5 { 36 } else { 46 };
        let mut size = ((h as f32 * 0.7) as i32).clamp(22, max);
        let mut suffix = 12.max(size * 43 / 100);
        while size > 16 && g.width(&text, -size) + g.width(unit, suffix) + 10. > (right - x) as f32
        {
            size -= 1;
            suffix = 11.max(size * 43 / 100);
        }
        let width = g.width(&text, -size);
        let shift = size as f32 * 0.22;
        g.text_f(
            &text,
            [x as f32, top as f32, width + 5., h as f32],
            -size,
            INK,
            0,
        );
        g.text_f(
            unit,
            [
                x as f32 + 5. + width,
                top as f32 + shift,
                52.,
                h as f32 - shift,
            ],
            suffix,
            DIM,
            0,
        );
        if percent {
            let bars = (right - x) / 5;
            let step = (right - x + 2) as f32 / bars as f32;
            let active = (bars as f32 * n.unwrap_or(0) as f32 / 100.).round_ties_even() as i32;
            for k in 0..bars {
                let color = if k >= active {
                    TRACK
                } else if k as f32 > bars as f32 * 0.35 {
                    ACCENT
                } else {
                    BLUE
                };
                g.rounded_f(
                    [
                        x as f32 + step * k as f32,
                        (r.bottom() - pad - 3) as f32,
                        step - 1.8,
                        5.,
                    ],
                    0.5,
                    color,
                    None,
                );
            }
        }
        if tall {
            let start = top + h + 8;
            self.chart(
                index,
                Area::new(x + 2, start, right - x - 4, bottom - start - 6),
            );
        } else if !percent {
            let start = (x + (right - x) / 2).max(x + width as i32 + suffix * 2 + 14);
            let baseline = bottom + if r.h < 104 { 3 } else { 1 };
            if right - start >= 38 {
                g.line(start, baseline, right, baseline, BORDER);
                self.chart(
                    index,
                    Area::new(
                        start,
                        top + 6,
                        right - start - 2,
                        10.max(baseline - top - 7),
                    ),
                );
            }
        }
    }
}
