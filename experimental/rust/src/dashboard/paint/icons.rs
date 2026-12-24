// SPDX-License-Identifier: MPL-2.0
//! The same 24 × 24 line glyphs as Art.cs, transformed directly into client coordinates.
use super::{Color, Panel};

impl Panel<'_> {
    pub(super) fn glyph(&self, id: &str, x: i32, y: i32, scale: f32, color: Color) {
        let g = self.g;
        let stroke = 1.65 * scale;
        let point = |a: f32, b: f32| [x as f32 + a * scale, y as f32 + b * scale];
        let bounds = |a, b, w: f32, h: f32| {
            let [l, t] = point(a, b);
            [l, t, w * scale, h * scale]
        };
        let line = |a, b, c, d| g.lines(&[point(a, b), point(c, d)], color, stroke, true);
        let rect = |a, b, w, h| g.rect(bounds(a, b, w, h), color, stroke);
        match id {
            "cpu" => {
                rect(4., 4., 16., 16.);
                rect(8., 8., 8., 8.);
                for i in [8., 12., 16.] {
                    line(i, 1., i, 4.);
                    line(i, 20., i, 23.);
                    line(1., i, 4., i);
                    line(20., i, 23., i);
                }
            }
            "bolt" => g.lines(
                &[
                    (14., 1.),
                    (3., 14.),
                    (11., 14.),
                    (10., 23.),
                    (21., 9.),
                    (13., 9.),
                    (14., 1.),
                ]
                .map(|(a, b)| point(a, b)),
                color,
                stroke,
                true,
            ),
            "gpu" => {
                rect(2., 5., 20., 13.);
                g.circle(bounds(5., 8., 7., 7.), color, stroke);
                line(16., 9., 19., 9.);
                line(16., 13., 19., 13.);
                line(7., 21., 14., 21.);
            }
            "pulse" => g.lines(
                &[
                    (1., 13.),
                    (6., 13.),
                    (10., 4.),
                    (14., 20.),
                    (17., 11.),
                    (23., 11.),
                ]
                .map(|(a, b)| point(a, b)),
                color,
                stroke,
                true,
            ),
            "board" => {
                rect(3., 2., 18., 20.);
                rect(7., 6., 7., 7.);
                line(17., 6., 17., 13.);
                line(7., 17., 10., 17.);
                line(14., 17., 17., 17.);
            }
            "ram" => {
                rect(1., 5., 22., 13.);
                for i in [5., 9., 13., 17.] {
                    line(i, 9., i, 13.);
                }
                line(4., 21., 10., 21.);
                line(14., 21., 20., 21.);
            }
            "monitor" => {
                line(4., 3., 20., 3.);
                line(4., 18., 20., 18.);
                for (edge, inset) in [(1., 4.), (23., 20.)] {
                    line(edge, 6., edge, 15.);
                    for (a, b) in [(3., 6.), (18., 15.)] {
                        g.bezier(
                            [
                                point(inset, a),
                                point(edge, a),
                                point(edge, a),
                                point(edge, b),
                            ],
                            color,
                            stroke,
                        );
                    }
                }
                line(12., 18., 12., 22.);
                line(7., 22., 17., 22.);
            }
            "fan" => {
                g.circle(bounds(10., 10., 4., 4.), color, stroke);
                let mut blade = [(10., 9.), (0., 9.), (6., -3.), (12., 3.), (12., 7.)];
                for _ in 0..4 {
                    let [a, b, c, d, e] = blade.map(|(x, y)| point(x, y));
                    g.bezier([a, b, c, d], color, stroke);
                    g.lines(&[d, e], color, stroke, true);
                    blade = blade.map(|(x, y)| (24. - y, x));
                }
            }
            "info" => {
                g.circle(bounds(2., 2., 20., 20.), color, stroke);
                line(12., 11., 12., 17.);
                line(12., 7., 12., 7.4);
            }
            _ => {}
        }
    }
}
