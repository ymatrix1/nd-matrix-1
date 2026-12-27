//! Section card, sub panel and evenly spread row.

use crate::modern_ui::theme::{self, tokens};
use egui::{Color32, CornerRadius, Stroke, Ui};

/// A section strip: the card of one engine bay with its accent bar.
#[derive(Debug, Clone, Copy)]
pub struct SectionCard {
    pub accent: Color32,
}

impl SectionCard {
    pub fn show(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
        let SectionCard { accent } = self;
        let target_h = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(egui::Id::new("ndm1_bay_row_height")))
            .unwrap_or(306.0)
            .max(306.0);
        let target_w = (ui.available_width() - 18.0).max(200.0);
        let resp = module_card_frame().show(ui, |ui| {
            ui.set_width(target_w);
            ui.set_min_height(target_h);
            add_contents(ui);
        });
        let r = resp.response.rect;
        let bar = egui::Rect::from_min_max(
            egui::Pos2::new(r.left() + 8.0, r.top() + 0.5),
            egui::Pos2::new(r.right() - 8.0, r.top() + 2.5),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(tokens::R_CAP), accent);
    }
}

/// The card frame of a section strip.
pub fn module_card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(theme::bg_surface())
        .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
        .corner_radius(CornerRadius::same(tokens::R_CARD))
        .inner_margin(egui::Margin::symmetric(8, 6))
}

/// An inset group inside a card.
#[derive(Debug, Clone, Copy, Default)]
pub struct Panel;

impl Panel {
    pub fn show(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
        let fill = if theme::is_light_mode() {
            tokens::LIGHT_SURFACE
        } else {
            tokens::panel_fill_dark()
        };
        egui::Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
            .corner_radius(CornerRadius::same(tokens::R_BUTTON))
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                add_contents(ui);
            });
    }
}

/// `count` boxes of `box_width` spread over the full width (`justify-content: space-around`).
#[derive(Debug, Clone, Copy)]
pub struct SpacedRow {
    pub count: usize,
    pub box_width: f32,
}

impl SpacedRow {
    pub fn show(self, ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
        let SpacedRow {
            count,
            box_width: knob_box_w,
        } = self;
        let avail = ui.available_width();
        let gap = ((avail - count as f32 * knob_box_w) / (count as f32 + 1.0)).max(6.0);
        ui.horizontal(|ui| {
            ui.add_space(gap);
            ui.spacing_mut().item_spacing.x = gap;
            body(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spaced_row_leaves_equal_gaps() {
        let ctx = egui::Context::default();
        let mut x = Vec::new();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(200.0);
                let row = SpacedRow {
                    count: 3,
                    box_width: 30.0,
                };
                row.show(ui, |ui| {
                    for _ in 0..3 {
                        x.push(
                            ui.allocate_exact_size(egui::vec2(30.0, 10.0), egui::Sense::hover())
                                .0
                                .left(),
                        );
                    }
                });
            });
        });
        assert!(((x[1] - x[0]) - (x[2] - x[1])).abs() < 0.01, "{x:?}");
    }
}
