//! The caption in front of a row of chips.

use crate::modern_ui::theme::{text_muted, tokens};
use egui::{Align, Layout, Ui, Vec2};

/// A caption in a column of [`tokens::CAPTION_WIDTH`], one chip high, so that the chips of the
/// rows under each other start at the same x and share their centre line with their caption.
#[derive(Debug, Clone, Copy)]
pub struct Caption<'a> {
    pub text: &'a str,
}

impl Caption<'_> {
    pub fn show(self, ui: &mut Ui) {
        let size = Vec2::new(tokens::CAPTION_WIDTH, tokens::CHIP_MIN.y);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(size);
            ui.label(
                egui::RichText::new(self.text)
                    .size(tokens::F_SMALL)
                    .family(crate::modern_ui::theme::skin::active().label_family())
                    .strong()
                    .color(text_muted()),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_of_any_length_take_the_same_column() {
        let ctx = egui::Context::default();
        let mut widths = Vec::new();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for text in ["MODEL", "PERCUSSION"] {
                    ui.horizontal(|ui| {
                        Caption { text }.show(ui);
                        widths.push(ui.cursor().left());
                    });
                }
            });
        });
        assert_eq!(widths[0], widths[1]);
    }
}
