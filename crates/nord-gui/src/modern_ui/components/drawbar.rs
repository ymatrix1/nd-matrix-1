//! Organ drawbar, `0..=8`, pulled down.

use super::name_slider;
use super::solid::Solid;
use super::{tag, Shown};
use crate::modern_ui::theme::{self, tokens};
use crate::modern_ui::theme::{accent_organ, dim_accent, text_muted};
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// Harmonic drawbar with its amount above and footage below.
#[derive(Debug, Clone, Copy)]
pub struct Drawbar<'a> {
    pub value: u8,
    pub footage: &'a str,
    pub is_white: bool,
    pub height: f32,
    /// LED mask of the ladder beside the bar (`ladders::drawbar_ladder`).
    pub leds: u8,
    /// Stable control id (nord-panel inventory id), recorded by [`tag`].
    pub id: Option<&'static str>,
}

impl Drawbar<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<u8> {
        let Drawbar {
            value,
            footage,
            is_white,
            height,
            leds,
            id,
        } = self;
        let mut current = value;
        let value = &mut current;
        let mut changed = false;
        let mut response = None;
        ui.allocate_ui_with_layout(
            Vec2::new(tokens::DRAWBAR_BOX_WIDTH, height + 36.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    egui::RichText::new(format!("{}", *value))
                        .size(tokens::F_LABEL)
                        .monospace()
                        .strong()
                        .color(accent_organ()),
                );
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(tokens::DRAWBAR_WIDTH, height),
                    Sense::click_and_drag(),
                );
                name_slider(ui, &resp, &format!("Drawbar {footage}"), f32::from(*value));
                tag(ui, &resp, id);
                response = Some(resp.clone());
                let resp = resp
                    .on_hover_cursor(egui::CursorIcon::ResizeVertical)
                    .on_hover_text(format!(
                        "Harmonic Drawbar {footage}: {}/8\nDrag vertically to adjust",
                        *value
                    ));
                if resp.clicked() || resp.dragged() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let norm = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                        let next = (norm * 8.0).round() as u8;
                        if next != *value {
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
                crate::modern_ui::ladders::drawbar_ladder(p, rect, leds);
                let norm = (*value as f32) / 8.0;
                let cap_y = (rect.top() + 6.0 + norm * (rect.height() - 12.0))
                    .clamp(rect.top() + 6.0, rect.bottom() - 6.0);
                let cap = Rect::from_center_size(
                    Pos2::new(rect.center().x, cap_y),
                    Vec2::new(rect.width() - 4.0, 8.0),
                );
                // Stop the amber bar cleanly at cap.top() so it never bleeds through the cap
                // when an inactive section uses `multiply_opacity`.
                let fill_bottom = (cap.top() + 0.5).max(rect.top() + 2.0);
                if fill_bottom > rect.top() + 2.5 {
                    let fill_rect = Rect::from_min_max(
                        Pos2::new(rect.left() + 3.0, rect.top() + 2.0),
                        Pos2::new(rect.right() - 3.0, fill_bottom),
                    );
                    p.rect_filled(
                        fill_rect,
                        CornerRadius {
                            nw: 2,
                            ne: 2,
                            sw: 0,
                            se: 0,
                        },
                        dim_accent(accent_organ(), 200),
                    );
                }
                let cap_col = if is_white {
                    Color32::WHITE
                } else {
                    tokens::SLATE_CAP
                };
                let solid = Solid::new(ui);
                solid.painter.rect(
                    cap,
                    crate::modern_ui::theme::corner(tokens::R_CAP),
                    solid.colour(cap_col),
                    Stroke::new(
                        0.8_f32,
                        if theme::is_light_mode() && is_white {
                            solid.colour(theme::border_strong())
                        } else {
                            Color32::TRANSPARENT
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                ui.label(
                    egui::RichText::new(footage)
                        .size(tokens::F_SMALL)
                        .monospace()
                        .color(text_muted()),
                );
            },
        );
        Shown {
            response: response.expect("the drawbar is always laid out"),
            event: changed.then_some(current),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::support::drag;

    #[test]
    fn dragging_down_pulls_the_bar_out() {
        let mut edit = None;
        drag(Pos2::new(15.0, 30.0), Pos2::new(15.0, 190.0), &mut |ui| {
            let bar = Drawbar {
                value: 0,
                footage: "8'",
                is_white: true,
                height: 70.0,
                leds: 0b111,
                id: None,
            };
            edit = bar.show(ui).event.or(edit);
        });
        assert_eq!(edit, Some(8));
    }

    /// An inactive section is drawn faded; its cap must not let the bar show through.
    #[test]
    fn the_cap_stays_opaque_in_a_faded_section() {
        let ctx = egui::Context::default();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.multiply_opacity(0.42);
                Drawbar {
                    value: 4,
                    footage: "8'",
                    is_white: true,
                    height: 70.0,
                    leds: 0,
                    id: None,
                }
                .show(ui);
            });
        });
        let cap = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if (r.rect.height() - 8.0).abs() < 0.01 => Some(r.fill),
                _ => None,
            })
            .next_back()
            .expect("cap");
        assert_eq!(cap.a(), 255);
    }
}
