//! The boxed number beside a slider.

use crate::modern_ui::theme::{self, accent_piano, tokens};
use egui::{Align2, FontId, Response, Sense, Stroke, Ui, Vec2};

/// Width and height of the box.
const SIZE: Vec2 = Vec2::new(42.0, 22.0);

/// `staged` marks a value the slider shows but has not applied yet.
pub(crate) struct ValueBox<'a> {
    pub text: &'a str,
    pub staged: bool,
}

impl ValueBox<'_> {
    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let ValueBox { text, staged } = self;
        let (rect, response) = ui.allocate_exact_size(SIZE, Sense::hover());
        let (border, ink) = if staged {
            (accent_piano(), accent_piano())
        } else {
            (theme::border_subtle(), theme::text_primary())
        };
        let p = ui.painter();
        p.rect(
            rect,
            theme::corner(tokens::R_CONTROL),
            theme::bg_inset(),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        let font = FontId::monospace(tokens::F_LABEL);
        p.text(rect.center(), Align2::CENTER_CENTER, text, font, ink);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_takes_the_same_box() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for text in ["100%", "1.00"] {
                    let value = ValueBox {
                        text,
                        staged: false,
                    };
                    assert_eq!(value.show(ui).rect.size(), SIZE);
                }
            });
        });
    }
}
