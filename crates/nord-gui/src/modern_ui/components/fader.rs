//! Vertical layer level fader, `0.0..=1.0`.

use super::name_slider;
use super::{tag, Shown};
use crate::modern_ui::theme::{self, tokens};
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::f32::consts::PI;

/// Layer volume fader.
#[derive(Debug, Clone, Copy)]
pub struct Fader {
    pub value: f32,
    pub accent: Color32,
    pub height: f32,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl Fader {
    pub fn show(self, ui: &mut Ui) -> Shown<f32> {
        let Fader {
            value,
            accent,
            height,
            id,
        } = self;
        let mut current = value;
        let value = &mut current;
        let mut changed = false;
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(tokens::FADER_WIDTH, height),
            Sense::click_and_drag(),
        );
        name_slider(ui, &resp, "Level", *value);
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text(format!(
                "Layer Level: {}%\nDrag vertically to adjust",
                (*value * 100.0).round() as u32
            ));
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let next = (1.0 - (pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                if (next - *value).abs() > 1e-4 {
                    *value = next;
                    changed = true;
                }
            }
        }
        let p = ui.painter();
        p.rect(
            rect,
            CornerRadius::same(tokens::R_SLOT),
            theme::bg_inset(),
            Stroke::new(1.0_f32, theme::border_subtle()),
            egui::StrokeKind::Inside,
        );
        // Single-mesh smooth vertical gradient with rounded bottom corners (zero seam at any opacity/zoom)
        let inner = rect.shrink(2.0);
        let fill_h = (*value * inner.height()).max(0.0);
        if fill_h > 1.0 {
            let bg = theme::bg_inset();
            let blend_opaque = |a: f32| -> Color32 {
                let mix = |b: u8, c: u8| -> u8 {
                    ((b as f32) * (1.0 - a) + (c as f32) * a).round() as u8
                };
                Color32::from_rgb(
                    mix(bg.r(), accent.r()),
                    mix(bg.g(), accent.g()),
                    mix(bg.b(), accent.b()),
                )
            };
            let top_c = blend_opaque(0.92);
            let bot_c = blend_opaque(0.38);
            let lerp_c = |t: f32| -> Color32 {
                let t = t.clamp(0.0, 1.0);
                let ch = |a: u8, b: u8| -> u8 {
                    ((a as f32) + ((b as f32) - (a as f32)) * t).round() as u8
                };
                Color32::from_rgb(
                    ch(top_c.r(), bot_c.r()),
                    ch(top_c.g(), bot_c.g()),
                    ch(top_c.b(), bot_c.b()),
                )
            };
            let top_y = inner.bottom() - fill_h;
            let r = 3.0_f32.min(fill_h).min(inner.width() * 0.5);
            let y_curve = (inner.bottom() - r).max(top_y);

            let mut rows: Vec<(f32, f32)> = Vec::with_capacity(7);
            rows.push((top_y, 0.0));
            if y_curve > top_y + 0.01 {
                rows.push((y_curve, 0.0));
            }
            const ARC_STEPS: usize = 5;
            for k in 1..=ARC_STEPS {
                let a = (k as f32 / ARC_STEPS as f32) * (PI * 0.5);
                let y = (y_curve + r * a.sin()).min(inner.bottom());
                let inset = r * (1.0 - a.cos());
                rows.push((y, inset));
            }

            let mut mesh = egui::Mesh::default();
            for &(y, inset) in &rows {
                let t = (y - top_y) / fill_h.max(1e-4);
                let col = lerp_c(t);
                mesh.colored_vertex(Pos2::new(inner.left() + inset, y), col);
                mesh.colored_vertex(Pos2::new(inner.right() - inset, y), col);
            }
            for i in 0..(rows.len() - 1) {
                let base = (i * 2) as u32;
                mesh.add_triangle(base, base + 1, base + 3);
                mesh.add_triangle(base, base + 3, base + 2);
            }
            p.add(egui::Shape::mesh(mesh));
        }
        let cap_y = (inner.bottom() - 2.5 - *value * (inner.height() - 5.0))
            .clamp(inner.top() + 2.5, inner.bottom() - 2.5);
        let cap = Rect::from_center_size(
            Pos2::new(inner.center().x, cap_y),
            Vec2::new(inner.width() + 1.0, 6.0),
        );
        p.rect_filled(
            cap.translate(Vec2::new(0.0, 1.2)),
            CornerRadius::same(tokens::R_CAP),
            Color32::from_black_alpha(if theme::is_light_mode() { 45 } else { 110 }),
        );
        if theme::is_light_mode() {
            p.rect(
                cap,
                CornerRadius::same(tokens::R_CAP),
                Color32::WHITE,
                Stroke::new(1.0_f32, theme::border_strong()),
                egui::StrokeKind::Inside,
            );
        } else {
            p.rect_filled(cap, CornerRadius::same(tokens::R_CAP), theme::TEXT_PRIMARY);
        }
        p.line_segment(grip_segment(cap), Stroke::new(1.0_f32, GRIP_COLOR));
        tag(ui, &resp, id);
        Shown {
            response: resp,
            event: changed.then_some(current),
        }
    }
}

const GRIP_INSET: f32 = 3.0;

/// The grip is a dark tint in both themes: the cap is light in both (white in light mode,
/// `TEXT_PRIMARY` in dark mode), so a white line vanished on a dark-mode cap.
/// ASSUMED: alpha 140 chosen by eye on the cap; the test `grip_line_contrasts_with_both_caps`
/// pins a composited contrast of at least 3:1 over each cap fill.
const GRIP_COLOR: Color32 = Color32::from_black_alpha(140);

fn grip_segment(cap: Rect) -> [Pos2; 2] {
    let y = cap.center().y.floor() + 0.5;
    [
        Pos2::new(cap.left() + GRIP_INSET, y),
        Pos2::new(cap.right() - GRIP_INSET, y),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::drag;

    #[test]
    fn dragging_to_the_bottom_closes_the_fader() {
        let mut edit = None;
        drag(Pos2::new(10.0, 40.0), Pos2::new(10.0, 150.0), &mut |ui| {
            let fader = Fader {
                value: 0.8,
                accent: Color32::WHITE,
                height: 100.0,
                id: None,
            };
            edit = fader.show(ui).event.or(edit);
        });
        assert_eq!(edit, Some(0.0));
    }

    /// Colour of `top` (with its alpha) laid over an opaque `under`, per channel in 0..255.
    fn composite(top: Color32, under: Color32) -> [f32; 3] {
        let a = f32::from(top.a()) / 255.0;
        let mix = |t: u8, u: u8| f32::from(t) * a + f32::from(u) * (1.0 - a);
        [
            mix(top.r(), under.r()),
            mix(top.g(), under.g()),
            mix(top.b(), under.b()),
        ]
    }

    /// WCAG relative luminance of an sRGB colour given in 0..255.
    fn luminance(rgb: [f32; 3]) -> f32 {
        let lin = |c: f32| {
            let c = c / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
    }

    #[test]
    fn grip_line_contrasts_with_both_caps() {
        // The caps the fader draws: white in light mode, TEXT_PRIMARY in dark mode.
        for cap in [Color32::WHITE, theme::TEXT_PRIMARY] {
            let line = luminance(composite(GRIP_COLOR, cap));
            let fill = luminance([f32::from(cap.r()), f32::from(cap.g()), f32::from(cap.b())]);
            let (hi, lo) = if fill > line {
                (fill, line)
            } else {
                (line, fill)
            };
            let ratio = (hi + 0.05) / (lo + 0.05);
            assert!(ratio >= 3.0, "grip on cap {cap:?} is only {ratio:.2}:1");
        }
    }

    #[test]
    fn grip_segment_is_centered_inset_and_pixel_aligned() {
        let cap = Rect::from_center_size(Pos2::new(18.0, 53.0), Vec2::new(17.0, 6.0));
        let [a, b] = grip_segment(cap);
        assert_eq!(a.y, 53.5);
        assert_eq!(b.y, 53.5);
        assert_eq!(a.x, cap.left() + GRIP_INSET);
        assert_eq!(b.x, cap.right() - GRIP_INSET);

        let cap_half = Rect::from_center_size(Pos2::new(18.0, 12.5), Vec2::new(17.0, 6.0));
        let [a, b] = grip_segment(cap_half);
        assert_eq!(a.y, 12.5);
        assert_eq!(b.y, 12.5);
    }

    #[test]
    fn cap_draws_centered_inset_pixel_aligned_grip_line() {
        let ctx = egui::Context::default();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                Fader {
                    value: 0.5,
                    accent: Color32::WHITE,
                    height: 90.0,
                    id: None,
                }
                .show(ui);
            });
        });
        let cap = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if (r.rect.height() - 6.0).abs() < 0.01 => Some(r.rect),
                _ => None,
            })
            .next_back()
            .expect("cap rect");
        let lines: Vec<([Pos2; 2], Stroke)> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::LineSegment { points, stroke } => Some((*points, *stroke)),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 1);
        let ([a, b], stroke) = lines[0];
        assert_eq!(a.y, b.y);
        assert_eq!(a.y.fract(), 0.5);
        assert!((a.y - cap.center().y).abs() <= 0.5);
        assert!(a.x > cap.left() && b.x < cap.right());
        assert!((a.x - cap.left() - (cap.right() - b.x)).abs() < 1e-4);
        assert_eq!(stroke.width, 1.0);
        assert_eq!(stroke.color, GRIP_COLOR);
    }
}
