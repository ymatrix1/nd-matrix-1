//! The LEDs beside one Organ layer fader: the level ladder (the level the engine plays, after
//! Morph) and the layer's AUX KB LED.

use crate::audio::AudioHandle;
use crate::modern_ui::ladders::{aux_led, level_ladder, Lane};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::accent_organ;
use egui::{Rect, Ui, Vec2};

/// The fader of a layer strip.
pub(super) const FADER: Vec2 = Vec2::new(20.0, 142.0);

/// Draws the LEDs of Organ layer `layer` (`0` = A) whose fader starts at `top_left`.
pub(super) fn layer_leds(
    ui: &mut Ui,
    top_left: egui::Pos2,
    audio: &AudioHandle,
    modern: &ModernUiState,
    layer: usize,
    (level, active): (f32, bool),
) {
    let fader = Rect::from_min_size(top_left, FADER);
    let t = audio.telemetry().latest();
    let lit = t.ladder_level(layer, level, active);
    level_ladder(ui, fader, lit, accent_organ(), Lane::WIDE);
    // The engine knows the flag once it publishes; before that the strip's own value counts.
    let aux = t.get().map_or(modern.kb.aux_of(layer), |_| t.aux(layer));
    aux_led(ui, fader, if layer == 0 { "A" } else { "B" }, aux);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_leds_stay_inside_the_layer_strip() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let modern = ModernUiState::new(true);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (top, before) = (ui.cursor().min, ui.min_rect());
                layer_leds(ui, top, &audio, &modern, 1, (0.5, true));
                assert_eq!(ui.min_rect(), before, "painted, never allocated");
            });
        });
    }
}
