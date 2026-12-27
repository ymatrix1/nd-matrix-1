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
            p.line_segment(
                [
                    Pos2::new(cap.left() + 1.0, cap.top() + 1.0),
                    Pos2::new(cap.right() - 1.0, cap.top() + 1.0),
                ],
                Stroke::new(1.0_f32, Color32::WHITE),
            );
        }
        tag(ui, &resp, id);
        Shown {
            response: resp,
            event: changed.then_some(current),
        }
    }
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
}
