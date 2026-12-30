//! The floating toast in the bottom right corner.

use egui::{Stroke, Vec2};

use crate::modern_ui::theme::{self, accent_fx};

/// Widest the toast's text grows before it wraps, in points.
/// ASSUMED: room for an error with a file name on one or two lines.
const MAX_WIDTH: f32 = 420.0;

/// Draws `msg` over everything else, anchored to the bottom right.
pub(super) fn show(ctx: &egui::Context, msg: String) {
    egui::Area::new(egui::Id::new("ndm1_toast"))
        .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -16.0))
        .order(egui::Order::Tooltip)
        .show(ctx, |ui| {
            // An `Area` wraps at the width it had last frame: without this a message longer
            // than the previous one stays as narrow as that one.
            ui.set_max_width(MAX_WIDTH.min(ctx.screen_rect().width() - 64.0));
            egui::Frame::NONE
                .fill(theme::bg_surface())
                .stroke(Stroke::new(1.0_f32, accent_fx()))
                .corner_radius(theme::corner(6))
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(msg)
                            .size(10.5)
                            .strong()
                            .color(theme::text_primary()),
                    );
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: egui::Vec2 = egui::vec2(900.0, 600.0);

    /// Rows, right edge and width of the toast text in the last of `frames` frames.
    fn draw(ctx: &egui::Context, msg: &str, frames: usize) -> (usize, f32, f32) {
        let mut last = None;
        for _ in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| show(ctx, msg.to_owned()));
            last = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == msg => {
                    let width = t.galley.size().x;
                    Some((t.galley.rows.len(), t.pos.x + width, width))
                }
                _ => None,
            });
        }
        last.expect("the toast text is drawn")
    }

    #[test]
    fn a_longer_message_after_a_short_one_stays_on_one_line() {
        let ctx = egui::Context::default();
        assert_eq!(draw(&ctx, "Pasted", 3).0, 1);
        let (rows, right, _) = draw(&ctx, "Please wait...", 3);
        assert_eq!(rows, 1);
        assert!(right <= SCREEN.x - 16.0, "inside the screen: {right}");
    }

    #[test]
    fn a_very_long_message_wraps_inside_the_screen() {
        let ctx = egui::Context::default();
        let long = "Error: could not load the file ".repeat(12);
        let (rows, right, width) = draw(&ctx, &long, 3);
        assert!(rows > 1);
        assert!(width <= MAX_WIDTH, "under the cap: {width}");
        assert!(right <= SCREEN.x - 16.0, "inside the screen: {right}");
    }
}
