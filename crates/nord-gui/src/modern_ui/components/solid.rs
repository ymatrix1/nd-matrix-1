//! Parts that stay opaque inside a faded section.

use crate::modern_ui::theme;
use egui::{Color32, Painter, Ui};

/// A painter for a part that sits over moving content, such as a fader cap. A section that is
/// off is drawn faded (`Ui::multiply_opacity`), which would let the content show through the
/// part: this painter does not fade, and [`Solid::colour`] mixes the fade into the colour.
pub(super) struct Solid {
    pub painter: Painter,
    fade: f32,
}

impl Solid {
    pub(super) fn new(ui: &Ui) -> Self {
        let mut painter = ui.painter().clone();
        painter.set_opacity(1.0);
        Solid {
            painter,
            fade: ui.opacity(),
        }
    }

    /// The opaque colour that `colour` looks like on a card at the section's opacity.
    pub(super) fn colour(&self, colour: Color32) -> Color32 {
        theme::bg_surface().lerp_to_gamma(colour, self.fade)
    }

    /// A tint or shadow laid over the part, faded with the section.
    pub(super) fn tint(&self, colour: Color32) -> Color32 {
        colour.gamma_multiply(self.fade)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faded_colour_is_opaque_and_full_opacity_keeps_it() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert_eq!(Solid::new(ui).colour(Color32::WHITE), Color32::WHITE);
                ui.multiply_opacity(0.42);
                let faded = Solid::new(ui).colour(Color32::WHITE);
                assert_eq!(faded.a(), 255);
                assert_ne!(faded, Color32::WHITE);
            });
        });
    }
}
