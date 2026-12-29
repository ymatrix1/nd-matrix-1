//! Vertical layer level fader, `0.0..=1.0`.

use super::name_slider;
use super::solid::Solid;
use super::{tag, Shown};
use crate::modern_ui::theme::{self, tokens};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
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
            crate::modern_ui::theme::corner(tokens::R_SLOT),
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
        let solid = Solid::new(ui);
        solid.painter.rect_filled(
            cap.translate(Vec2::new(0.0, 1.2)),
            crate::modern_ui::theme::corner(tokens::R_CAP),
            solid.tint(Color32::from_black_alpha(if theme::is_light_mode() {
                45
            } else {
                110
            })),
        );
        if theme::is_light_mode() {
            solid.painter.rect(
                cap,
                crate::modern_ui::theme::corner(tokens::R_CAP),
                solid.colour(Color32::WHITE),
                Stroke::new(1.0_f32, solid.colour(theme::border_strong())),
                egui::StrokeKind::Inside,
            );
        } else {
            solid.painter.rect_filled(
                cap,
                crate::modern_ui::theme::corner(tokens::R_CAP),
                solid.colour(theme::raw_text()),
            );
        }
        paint_grip(&solid, cap);
        tag(ui, &resp, id);
        Shown {
            response: resp,
            event: changed.then_some(current),
        }
    }
}

/// The grip line's tint, in both themes: the caps are light, so it is a dark one.
///
/// ASSUMED: the strength is the owner's "more transparent" than their mock-up, by eye.
const GRIP: Color32 = Color32::from_black_alpha(115);
/// Space between the grip line and each side of the cap.
const GRIP_INSET: f32 = 4.0;

/// One short line across the middle of `cap`, about a point thick, on whole pixels.
fn paint_grip(solid: &Solid, cap: Rect) {
    let p = &solid.painter;
    let ppp = p.ctx().pixels_per_point();
    let thick = ppp.round().max(1.0);
    let top = (cap.center().y * ppp - thick / 2.0).round();
    let line = Rect::from_min_max(
        Pos2::new(cap.left() + GRIP_INSET, top / ppp),
        Pos2::new(cap.right() - GRIP_INSET, (top + thick) / ppp),
    );
    p.rect_filled(line, 0.0, solid.tint(GRIP));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::drag;

    /// The grip is one soft line across the middle of the cap, on whole pixels so it stays sharp.
    #[test]
    fn the_cap_has_one_soft_grip_line_in_its_middle() {
        for ppp in [1.0, 1.25, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut out = None;
            for _ in 0..2 {
                out = Some(ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        Fader {
                            value: 0.37,
                            accent: Color32::WHITE,
                            height: 100.0,
                            id: None,
                        }
                        .show(ui);
                    });
                }));
            }
            let rects: Vec<_> = out
                .unwrap()
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Rect(r) => Some((r.rect, r.fill)),
                    _ => None,
                })
                .collect();
            let (grip, tint) = *rects.last().unwrap();
            let cap = rects[rects.len() - 2].0;
            assert_eq!(tint, GRIP, "{ppp}");
            assert!(tint.a() < 160, "soft");
            assert!((grip.center().x - cap.center().x).abs() < 0.05, "{ppp}");
            assert!(
                (grip.center().y - cap.center().y).abs() <= 0.5 / ppp + 0.01,
                "{ppp}"
            );
            assert!(grip.left() - cap.left() >= 3.0, "inset");
            for v in [grip.top() * ppp, grip.bottom() * ppp] {
                assert!((v - v.round()).abs() < 0.01, "{ppp}: {v} between pixels");
            }
            assert!((grip.height() * ppp - ppp.round()).abs() < 0.01, "{ppp}");
        }
    }

    /// An inactive section is drawn faded; its caps must not let the bar show through.
    #[test]
    fn the_cap_stays_opaque_in_a_faded_section() {
        let ctx = egui::Context::default();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.multiply_opacity(0.42);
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
                egui::Shape::Rect(r) if (r.rect.height() - 6.0).abs() < 0.01 => Some(r.fill),
                _ => None,
            })
            .next_back()
            .expect("cap");
        assert_eq!(cap.a(), 255);
    }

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
