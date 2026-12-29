//! A layer level fader with its LED ladder (manual p.7, p.18) for the Piano and Synth strips. The
//! Organ strip paints its ladder in `organ_leds`, together with the AUX KB LED.

use crate::audio::AudioHandle;
use crate::modern_ui::ladders::{level_ladder, Lane};
use crate::modern_ui::widgets::vertical_fader;
use egui::{Color32, Rect, Ui, Vec2};

/// Fader height of a layer strip.
const HEIGHT: f32 = 142.0;

/// The fader of engine layer `layer` (`2..=3` Piano, `4..=6` Synth) and the ladder of the level
/// the engine plays (after Morph). `true` when the fader moved.
pub(super) fn layer_fader(
    ui: &mut Ui,
    audio: &AudioHandle,
    layer: usize,
    active: bool,
    level: &mut f32,
    (accent, lane): (Color32, Lane),
) -> bool {
    let top_left = ui.cursor().min;
    let moved = vertical_fader(ui, level, accent, HEIGHT);
    let width = crate::modern_ui::theme::tokens::FADER_WIDTH;
    let fader = Rect::from_min_size(top_left, Vec2::new(width, HEIGHT));
    let lit = audio
        .telemetry()
        .latest()
        .ladder_level(layer, *level, active);
    level_ladder(ui, fader, lit, accent, lane);
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::bays::{render_piano_bay, render_synth_bay};
    use crate::modern_ui::ladders::LEVEL_LEDS;
    use crate::modern_ui::state::ModernUiState;
    use crate::modern_ui::theme::{accent_piano, accent_synth};
    use crate::panel::Stage4PanelState;
    use egui::{Pos2, Shape};

    fn flatten(shape: Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(v) => v.into_iter().for_each(|s| flatten(s, out)),
            s => out.push(s),
        }
    }

    /// `(lit, all)` segments of the ladders `width` wide that one frame of `bay` paints.
    fn ladder(width: f32, accent: Color32, bay: impl Fn(&mut Ui)) -> (usize, usize) {
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 700.0))),
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| bay(ui));
        });
        let mut shapes = Vec::new();
        out.shapes
            .into_iter()
            .for_each(|s| flatten(s.shape, &mut shapes));
        let segments: Vec<bool> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r)
                    if (r.rect.width() - width).abs() < 0.01 && r.rect.height() < 20.0 =>
                {
                    Some(r.fill == accent)
                }
                _ => None,
            })
            .collect();
        (segments.iter().filter(|l| **l).count(), segments.len())
    }

    #[test]
    fn each_piano_layer_has_a_level_ladder() {
        let paint = |ui: &mut Ui| {
            let (audio, _rx) = AudioHandle::new();
            let mut state = Stage4PanelState {
                piano_a_active: true,
                piano_a_level: 1.0,
                piano_b_active: false,
                // A missing piano library replaces the strip with the load prompt.
                loaded_piano_name: Some("Grand".into()),
                ..Default::default()
            };
            let mut modern = ModernUiState::new(true);
            render_piano_bay(
                ui,
                &mut state,
                &mut modern,
                &audio,
                &crate::library::BackupLibraryState::default(),
            );
        };
        assert_eq!(
            ladder(Lane::WIDE.width, accent_piano(), paint),
            (LEVEL_LEDS, 2 * LEVEL_LEDS)
        );
    }

    #[test]
    fn each_synth_layer_has_a_level_ladder() {
        let paint = |ui: &mut Ui| {
            let (audio, _rx) = AudioHandle::new();
            let mut state = Stage4PanelState {
                synth_a_active: true,
                synth_a_level: 0.5,
                synth_b_active: true,
                synth_b_level: 1.0,
                synth_c_active: false,
                ..Default::default()
            };
            render_synth_bay(ui, &mut state, &mut ModernUiState::new(true), &audio);
        };
        assert_eq!(
            ladder(Lane::NARROW.width, accent_synth(), paint),
            (6 + LEVEL_LEDS, 3 * LEVEL_LEDS)
        );
    }
}
