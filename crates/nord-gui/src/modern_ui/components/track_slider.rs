//! The horizontal slider: a thin rail and a knob a little taller than it.

use crate::modern_ui::theme::{self, accent_piano};
use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

/// Hit area of the slider.
const SIZE: Vec2 = Vec2::new(144.0, 22.0);
/// Space at each end so the knob stays inside the hit area.
const PAD: f32 = 7.0;
/// Half the rail's height, and the knob radius at rest and under the pointer. ASSUMED: by eye.
const RAIL_HALF: f32 = 2.5;
const KNOB: f32 = 5.8;
const KNOB_HOT: f32 = 6.5;

/// Where a slider is on screen. The caller owns the value: it reads the pointer with
/// [`TrackSlider::fraction`] and draws with [`TrackSlider::paint`].
pub(crate) struct TrackSlider {
    pub response: Response,
    rect: Rect,
}

impl TrackSlider {
    pub(crate) fn allocate(ui: &mut Ui) -> Self {
        let (rect, response) = ui.allocate_exact_size(SIZE, Sense::click_and_drag());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        TrackSlider { response, rect }
    }

    /// The position of `x` along the rail, `0.0..=1.0`.
    pub(crate) fn fraction(&self, x: f32) -> f32 {
        ((x - (self.rect.left() + PAD)) / (self.rect.width() - PAD * 2.0).max(1.0)).clamp(0.0, 1.0)
    }

    pub(crate) fn paint(&self, ui: &Ui, fraction: f32) {
        let p = ui.painter();
        let mid = self.rect.center().y;
        let rail = Rect::from_min_max(
            Pos2::new(self.rect.left() + PAD, mid - RAIL_HALF),
            Pos2::new(self.rect.right() - PAD, mid + RAIL_HALF),
        );
        p.rect(
            rail,
            theme::corner(3),
            theme::bg_inset(),
            Stroke::new(1.0_f32, theme::border_subtle()),
            egui::StrokeKind::Inside,
        );
        let x = rail.left() + fraction.clamp(0.0, 1.0) * rail.width();
        if x > rail.left() + 1.0 {
            let fill = Rect::from_min_max(rail.min, Pos2::new(x, rail.bottom()));
            p.rect_filled(fill, theme::corner(3), accent_piano());
        }
        let hot = self.response.hovered() || self.response.dragged();
        let r = if hot { KNOB_HOT } else { KNOB };
        let knob = Pos2::new(x, mid);
        p.circle_filled(knob, r, Color32::WHITE);
        p.circle_stroke(knob, r, Stroke::new(1.6_f32, accent_piano()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_knob_is_centred_on_the_rail_and_close_to_its_size() {
        let ctx = egui::Context::default();
        let mut fractions = Vec::new();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let slider = TrackSlider::allocate(ui);
                let left = slider.rect.left();
                fractions = vec![slider.fraction(left), slider.fraction(left + SIZE.x)];
                slider.paint(ui, 0.5);
            });
        });
        assert_eq!(fractions, [0.0, 1.0]);
        let knob = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Circle(c) => Some((c.center, c.radius)),
                _ => None,
            })
            .expect("a knob");
        let rail = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if (r.rect.height() - 2.0 * RAIL_HALF).abs() < 0.01 => {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("a rail");
        assert!((knob.0.y - rail.center().y).abs() < 0.01);
        assert!(knob.1 <= rail.height() * 1.5, "{}", knob.1);
    }
}
