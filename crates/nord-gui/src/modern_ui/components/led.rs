//! Status LED dot.

use crate::modern_ui::theme::dim_accent;
use crate::modern_ui::theme::tokens;
use egui::{Color32, Sense, Ui, Vec2};

/// Status LED of an effect or morph card header.
#[derive(Debug, Clone, Copy)]
pub struct LedDot {
    pub on: bool,
    pub accent: Color32,
}

impl LedDot {
    pub fn show(self, ui: &mut Ui) {
        let LedDot { on, accent } = self;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(tokens::LED_BOX), Sense::hover());
        let c = rect.center();
        let fill = if on { accent } else { tokens::LED_OFF };
        if on {
            ui.painter().circle_filled(c, 4.0, dim_accent(accent, 55));
        }
        ui.painter().circle_filled(c, 2.7, fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lit_led_has_a_halo() {
        let count = |on| {
            let ctx = egui::Context::default();
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    LedDot {
                        on,
                        accent: Color32::WHITE,
                    }
                    .show(ui)
                });
            });
            out.shapes
                .iter()
                .filter(|s| matches!(s.shape, egui::Shape::Circle(_)))
                .count()
        };
        assert_eq!((count(false), count(true)), (1, 2));
    }
}
