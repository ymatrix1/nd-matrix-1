//! VOICE (Mono / Legato), GLIDE and UNISON of the focused layer (manual p.34-35).

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::bays::sub_panel;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::synth_voice::glide_secs;
use crate::modern_ui::theme::{ACCENT_SYNTH, TEXT_MUTED};
use crate::modern_ui::widgets::{arc_knob, chip_button};
use egui::Ui;

pub(super) fn show(
    ui: &mut Ui,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    v: &mut SynthView,
    sf: usize,
) {
    let send = |modern: &mut ModernUiState, p: SynthParam| {
        audio.send_command(AudioCommand::Synth(SynthEdit::Param(
            SynthTarget::Layer(sf as u8),
            p,
        )));
        modern.dirty = true;
    };
    let voice = &mut v.tabs.voice;
    let caption = |ui: &mut Ui, text: &str| {
        ui.label(
            egui::RichText::new(text)
                .size(9.0)
                .strong()
                .color(TEXT_MUTED),
        );
    };
    sub_panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            caption(ui, "VOICE");
            // With both off the layer is polyphonic, as the panel's two LEDs.
            for (mode, label) in [(1u8, "Mono"), (2, "Legato")] {
                if chip_button(ui, label, voice.mode == mode, ACCENT_SYNTH).clicked() {
                    voice.mode = if voice.mode == mode { 0 } else { mode };
                    send(modern, SynthParam::Voice(voice.mode));
                }
            }
            caption(ui, "UNISON");
            for (level, label) in [(1u8, "1"), (2, "2"), (3, "3")] {
                if chip_button(ui, label, voice.unison == level, ACCENT_SYNTH).clicked() {
                    voice.unison = if voice.unison == level { 0 } else { level };
                    send(modern, SynthParam::Unison(voice.unison));
                }
            }
        });
        if arc_knob(
            ui,
            "Glide",
            &mut voice.glide,
            0.0,
            10.0,
            0.0,
            "",
            ACCENT_SYNTH,
            25.0,
            false,
        ) {
            send(modern, SynthParam::Glide(glide_secs(voice.glide)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::bays::synth::testing::paints;

    #[test]
    fn it_names_the_voice_glide_and_unison_controls() {
        let text = paints(|ui, modern, audio, v, sf, _| show(ui, modern, audio, v, sf));
        for label in ["VOICE", "Mono", "Legato", "UNISON", "Glide"] {
            assert!(text.iter().any(|t| t == label), "{label}: {text:?}");
        }
    }
}
