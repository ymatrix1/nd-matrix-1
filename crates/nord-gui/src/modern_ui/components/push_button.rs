//! A worded push button, `tokens::BUTTON_HEIGHT` high.

use super::Shown;
use crate::modern_ui::theme::{self, accent_piano, dim_accent, tokens};
use egui::{Stroke, Ui};

/// `active` tints it with the accent, for a button that shows the current choice.
#[derive(Debug, Clone, Copy)]
pub struct PushButton<'a> {
    pub label: &'a str,
    pub width: f32,
    pub active: bool,
}

impl PushButton<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown<()> {
        let PushButton {
            label,
            width,
            active,
        } = self;
        let (fill, border, ink) = if active {
            (
                dim_accent(accent_piano(), 36),
                accent_piano(),
                accent_piano(),
            )
        } else {
            (
                theme::bg_surface_2(),
                theme::border_subtle(),
                theme::text_secondary(),
            )
        };
        let text = egui::RichText::new(label)
            .size(tokens::F_LABEL)
            .strong()
            .color(ink);
        let button = egui::Button::new(text)
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(theme::corner(tokens::R_CONTROL));
        let resp = ui
            .add_sized([width, tokens::BUTTON_HEIGHT], button)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        Shown::clicked(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_as_high_as_every_push_button() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let button = PushButton {
                    label: "Reset",
                    width: 48.0,
                    active: false,
                };
                let rect = button.show(ui).response.rect;
                assert_eq!(rect.size(), egui::vec2(48.0, tokens::BUTTON_HEIGHT));
            });
        });
    }
}
