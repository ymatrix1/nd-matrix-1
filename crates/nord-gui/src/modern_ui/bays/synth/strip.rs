//! The A/B/C layer strip: power, faders, zones, pedal flags and octave.

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::bays::layer_fader::layer_fader;
use crate::modern_ui::bays::{layer_controls, zone_and_flags_strip};
use crate::modern_ui::ladders::Lane;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::accent_synth;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::zones::Section;
use crate::panel::Stage4PanelState;
use egui::Ui;

pub(super) fn show(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    v: &mut SynthView,
    sf: usize,
) {
    // Left Layer Strip (A/B/C)
    ui.vertical(|ui| {
        ui.set_width(tokens::STRIP_COLUMN);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for (idx, (lbl, act, lvl)) in [
                ("A", &mut state.synth_a_active, &mut state.synth_a_level),
                ("B", &mut state.synth_b_active, &mut state.synth_b_level),
                ("C", &mut state.synth_c_active, &mut state.synth_c_level),
            ]
            .into_iter()
            .enumerate()
            {
                ui.vertical(|ui| {
                    if layer_controls(
                        ui,
                        lbl,
                        act,
                        &mut modern.kb,
                        Section::Synth,
                        idx,
                        accent_synth(),
                    ) {
                        audio.send_command(AudioCommand::SetLayerActive(4 + idx, *act));
                    }
                    let lane = (accent_synth(), Lane::NARROW);
                    if layer_fader(ui, audio, 4 + idx, *act, lvl, lane) {
                        let cmd = match idx {
                            0 => AudioCommand::SetSynthLevel(*lvl),
                            1 => AudioCommand::SetSynthBLevel(*lvl),
                            _ => AudioCommand::SetSynthCLevel(*lvl),
                        };
                        audio.send_command(cmd);
                        modern.dirty = true;
                    }
                });
            }
        });
        let focus = modern.kb.focus(Section::Synth) as u8;
        let mut zones = modern.kb.zones(Section::Synth);
        let mut aux = modern.kb.aux(Section::Synth);
        let layer = usize::from(focus);
        let before = (zones, modern.synth_sus, state.synth_ui.pstick[layer], aux);
        let (oct_chg, flags_chg) = zone_and_flags_strip(
            ui,
            accent_synth(),
            &mut v.octave,
            &mut modern.synth_sus,
            &mut state.synth_ui.pstick[layer],
            &mut aux,
            &mut zones,
            state.split_active,
        );
        if oct_chg {
            audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                SynthTarget::Layer(sf as u8),
                SynthParam::Octave(v.octave),
            )));
            modern.dirty = true;
        }
        if flags_chg {
            modern.kb.set_zones(Section::Synth, zones);
            modern.kb.set_aux(Section::Synth, aux);
            // Only what was clicked: the other values belong to the program.
            if zones != before.0 {
                audio.send_command(AudioCommand::Synth(SynthEdit::Zone {
                    layer: focus,
                    leds: zones,
                }));
            }
            if modern.synth_sus != before.1 {
                audio.send_command(AudioCommand::Synth(SynthEdit::Sustped(modern.synth_sus)));
            }
            if state.synth_ui.pstick[layer] != before.2 {
                // The strip's PB chip is the whole section, as before.
                state.synth_ui.pstick = [state.synth_ui.pstick[layer]; 3];
                audio.send_command(AudioCommand::Synth(SynthEdit::Pstick(
                    state.synth_ui.pstick[layer],
                )));
            }
            if aux != before.3 {
                audio.send_command(AudioCommand::Synth(SynthEdit::AuxKb {
                    layer: focus,
                    on: aux,
                }));
            }
            modern.dirty = true;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lays_out_three_layer_columns() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut v = SynthView::from_state(&state, &modern);
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, &mut state, &mut modern, &audio, &mut v, 0)
            });
        });
        for letter in ["A", "B", "C"] {
            assert!(out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == letter)));
        }
    }
}
