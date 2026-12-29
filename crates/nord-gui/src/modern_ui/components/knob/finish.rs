//! The painted knob: track, value arc, body and pointer, in the finish of the active style
//! (`theme::skin::KnobFinish`). The geometry (diameter, hit box) is the same in every finish.

use crate::modern_ui::theme::skin::{self, KnobFinish};
use crate::modern_ui::theme::{self, accent_morph, dim_accent, tokens};
use egui::{Color32, Painter, Pos2, Stroke, Vec2};

/// -135 degrees from the top.
const START: f32 = -2.356_194_5;
/// 270 degrees.
const SWEEP: f32 = 4.712_389;

/// What is drawn.
#[derive(Debug, Clone, Copy)]
pub(super) struct Face {
    pub center: Pos2,
    pub diameter: f32,
    /// Position, `0.0..=1.0`.
    pub norm: f32,
    pub accent: Color32,
    /// Hovered or dragged.
    pub lifted: bool,
    pub morph_highlight: bool,
}

pub(super) fn paint(p: &Painter, face: Face) {
    let Face {
        center: c,
        diameter,
        norm,
        accent,
        lifted,
        morph_highlight,
    } = face;
    let finish = skin::active().knob;
    let r_track = diameter * 0.43;
    let r_body = match finish {
        KnobFinish::Flat => diameter * 0.32,
        KnobFinish::Ticks => diameter * 0.33,
        KnobFinish::Arc | KnobFinish::Glow => diameter * 0.30,
    };
    let at = START + norm * SWEEP;

    if finish == KnobFinish::Ticks {
        paint_ticks(p, c, diameter, norm, accent);
    } else {
        paint_arc(
            p,
            c,
            r_track,
            START,
            START + SWEEP,
            2.8,
            theme::border_subtle(),
        );
        if norm > 0.005 {
            match finish {
                KnobFinish::Flat => paint_arc(p, c, r_track, START, at, 2.8, accent),
                KnobFinish::Glow => {
                    paint_arc(p, c, r_track, START, at, 8.0, dim_accent(accent, 28));
                    paint_arc(p, c, r_track, START, at, 5.0, dim_accent(accent, 70));
                    paint_arc(p, c, r_track, START, at, 2.6, accent);
                }
                _ => {
                    paint_arc(p, c, r_track, START, at, 5.2, dim_accent(accent, 42));
                    paint_arc(p, c, r_track, START, at, 2.6, accent);
                }
            }
        }
    }
    if morph_highlight {
        let end = (at + 1.0).min(START + SWEEP);
        paint_arc(p, c, r_track + 2.8, at, end, 1.8, accent_morph());
    }

    // Body: drop shadow, fill, border and top rim highlight (none on a flat knob).
    let light = theme::is_light_mode();
    if finish != KnobFinish::Flat {
        p.circle_filled(
            c + Vec2::new(0.0, 1.5),
            r_body + 0.5,
            Color32::from_black_alpha(if light { 28 } else { 120 }),
        );
    }
    let colors = theme::colors();
    let fill = match (theme::studio_light(), lifted) {
        (true, true) => tokens::LIGHT_SURFACE,
        (true, false) => Color32::WHITE,
        (false, true) => colors.knob_body_hover,
        (false, false) => colors.knob_body,
    };
    p.circle(
        c,
        r_body,
        fill,
        Stroke::new(1.0_f32, theme::border_strong()),
    );
    if finish != KnobFinish::Flat {
        p.circle_stroke(
            c,
            (r_body - 1.2).max(2.0),
            Stroke::new(
                0.8_f32,
                if light {
                    Color32::from_black_alpha(12)
                } else {
                    Color32::from_white_alpha(18)
                },
            ),
        );
    }

    let pointer = if theme::studio_light() {
        theme::text_primary()
    } else {
        colors.knob_pointer
    };
    let dir = Vec2::new(at.sin(), -at.cos());
    p.line_segment(
        [c + dir * (r_body * 0.22), c + dir * (r_body * 0.88)],
        Stroke::new(2.0_f32, pointer),
    );
}

/// Nine scale marks; those up to the position are in the accent.
fn paint_ticks(p: &Painter, c: Pos2, diameter: f32, norm: f32, accent: Color32) {
    for i in 0..9 {
        let t = i as f32 / 8.0;
        let a = START + t * SWEEP;
        let dir = Vec2::new(a.sin(), -a.cos());
        let color = if norm > 0.005 && t <= norm + 0.001 {
            accent
        } else {
            theme::border_strong()
        };
        p.line_segment(
            [c + dir * (diameter * 0.39), c + dir * (diameter * 0.49)],
            Stroke::new(1.3_f32, color),
        );
    }
}

fn paint_arc(p: &Painter, center: Pos2, radius: f32, a0: f32, a1: f32, width: f32, color: Color32) {
    let steps = 22;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = a0 + (i as f32 / steps as f32) * (a1 - a0);
            Pos2::new(center.x + radius * a.sin(), center.y - radius * a.cos())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(width, color)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_paints_inside_the_knob_box() {
        for style in skin::ALL {
            skin::set_active(*style);
            let ctx = egui::Context::default();
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    paint(
                        ui.painter(),
                        Face {
                            center: Pos2::new(100.0, 100.0),
                            diameter: 30.0,
                            norm: 0.7,
                            accent: Color32::WHITE,
                            lifted: false,
                            morph_highlight: true,
                        },
                    );
                });
            });
            let knob = egui::Rect::from_center_size(Pos2::new(100.0, 100.0), Vec2::splat(40.0));
            let painted: Vec<_> = out
                .shapes
                .iter()
                .map(|s| s.shape.visual_bounding_rect())
                .filter(|r| r.width() < 100.0 && r.is_positive())
                .collect();
            assert!(!painted.is_empty(), "{}", style.id);
            for r in painted {
                assert!(knob.contains_rect(r), "{}: {r:?}", style.id);
            }
        }
        skin::set_active(skin::Skin::CURRENT);
    }
}
