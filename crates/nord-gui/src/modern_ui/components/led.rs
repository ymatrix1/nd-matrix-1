//! Status LED dot.

use crate::modern_ui::theme::dim_accent;
use crate::modern_ui::theme::skin::LedFinish;
use crate::modern_ui::theme::{self, tokens};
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
        let fill = if on {
            accent
        } else {
            if theme::studio_light() {
                theme::border_strong()
            } else {
                theme::colors().led_off
            }
        };
        let p = ui.painter();
        match theme::skin::active().led {
            LedFinish::Dot => {
                if on {
                    p.circle_filled(c, 4.0, dim_accent(accent, 55));
                }
                p.circle_filled(c, 2.7, fill);
            }
            LedFinish::Square => {
                let dot = egui::Rect::from_center_size(c, Vec2::splat(5.0));
                p.rect_filled(dot, 0.0, fill);
            }
            LedFinish::Jewel => {
                p.circle(
                    c,
                    3.5,
                    fill,
                    egui::Stroke::new(1.0_f32, theme::border_strong()),
                );
                if on {
                    p.circle_filled(c - Vec2::splat(1.0), 0.9, Color32::from_white_alpha(170));
                }
            }
        }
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
