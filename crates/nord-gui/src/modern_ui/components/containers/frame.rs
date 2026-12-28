//! The trim of a section card in the finish of the active style (`theme::skin::CardFinish`),
//! painted over the card without changing its size.

use crate::modern_ui::theme::skin::{self, CardFinish};
use crate::modern_ui::theme::{self, tokens};
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};

pub(super) fn decorate(p: &Painter, r: Rect, accent: Color32) {
    let line = |x0: f32, x1: f32, y: f32, h: f32| {
        Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + h))
    };
    let bar = line(r.left() + 8.0, r.right() - 8.0, r.top() + 0.5, 2.0);
    let radius = theme::corner(tokens::R_CARD);
    match skin::active().card {
        CardFinish::AccentBar => {
            p.rect_filled(bar, theme::corner(tokens::R_CAP), accent);
        }
        CardFinish::Hairline => {
            let y = r.top() + 1.0;
            p.rect_filled(line(r.left() + 1.0, r.right() - 1.0, y, 1.0), 0.0, accent);
        }
        CardFinish::Shadow => {
            // outside the border, so nothing of the card is covered
            for (grow, alpha) in [(1.0, 90), (2.0, 50), (3.0, 25)] {
                p.rect_stroke(
                    r.expand(grow),
                    radius,
                    Stroke::new(1.0_f32, Color32::from_black_alpha(alpha)),
                    StrokeKind::Middle,
                );
            }
            p.rect_filled(bar, theme::corner(tokens::R_CAP), accent);
        }
        CardFinish::Bevel => {
            let (x0, x1) = (r.left() + 3.0, r.right() - 3.0);
            p.rect_filled(
                line(x0, x1, r.top() + 1.0, 1.0),
                0.0,
                Color32::from_white_alpha(190),
            );
            p.rect_filled(
                line(x0, x1, r.bottom() - 2.0, 1.0),
                0.0,
                Color32::from_black_alpha(45),
            );
            let mark = line(r.left() + 8.0, r.left() + 56.0, r.top() + 2.0, 2.0);
            p.rect_filled(mark, 0.0, accent);
        }
        CardFinish::DoubleFrame => {
            p.rect_stroke(
                r.shrink(3.0),
                radius,
                Stroke::new(1.0_f32, theme::border_subtle()),
                StrokeKind::Inside,
            );
            p.rect_filled(bar, theme::corner(tokens::R_CAP), accent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_trims_a_card() {
        for style in skin::ALL {
            skin::set_active(*style);
            let ctx = egui::Context::default();
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let card = Rect::from_min_max(Pos2::new(20.0, 20.0), Pos2::new(220.0, 120.0));
                    decorate(ui.painter(), card, Color32::WHITE);
                });
            });
            assert!(!out.shapes.is_empty(), "{}", style.id);
        }
        skin::set_active(skin::Skin::CURRENT);
    }
}
