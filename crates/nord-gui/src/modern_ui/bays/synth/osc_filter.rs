//! Osc & Filter sub-tab: oscillator mode, voice modes and the filter.

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::bays::{spaced_knob_row, sub_panel};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{accent_synth, text_muted};
use crate::modern_ui::widgets::{arc_knob, chip_button, modern_select};
use egui::Ui;
use nord_core::synth::{FilterModel, SynthOscMode};
use nord_core::synth_types::{NotePriority, VibratoMode};

pub(super) fn show(
    ui: &mut Ui,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    v: &mut SynthView,
    sf: usize,
    morph: bool,
) {
    sub_panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (lbl, m) in [
                ("Analog", SynthOscMode::Analog),
                ("Wavetbl", SynthOscMode::Wavetable),
                ("FM", SynthOscMode::Fm),
                ("Sample", SynthOscMode::Sample),
            ] {
                if chip_button(ui, lbl, v.osc_mode == m, accent_synth()).clicked() {
                    v.osc_mode = m;
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::Layer(sf as u8),
                        SynthParam::OscMode(m),
                    )));
                    modern.dirty = true;
                }
            }
        });
        ui.horizontal(|ui| {
            if arc_knob(
                ui,
                "Detune",
                &mut v.detune,
                0.0,
                1.0,
                0.2,
                "%",
                accent_synth(),
                28.0,
                morph,
            ) {
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::Detune(v.detune),
                )));
                modern.dirty = true;
            }
            if arc_knob(
                ui,
                "Drive",
                &mut v.drive,
                0.0,
                1.0,
                0.15,
                "%",
                accent_synth(),
                28.0,
                false,
            ) {
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::FilterDrive(v.drive),
                )));
                modern.dirty = true;
            }
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("VIB / PRIO")
                        .size(8.5)
                        .strong()
                        .color(text_muted()),
                );
                const VIB_OPTS: [(&str, usize); 4] = [
                    ("Vib: Off", 0),
                    ("Vib: Wheel", 1),
                    ("Vib: AT", 2),
                    ("Vib: Delay", 3),
                ];
                const VIB_MODES: [VibratoMode; 4] = [
                    VibratoMode::Off,
                    VibratoMode::Wheel,
                    VibratoMode::Aftertouch,
                    VibratoMode::Delay,
                ];
                if modern_select(
                    ui,
                    "modern_synth_vib",
                    &mut v.tabs.vibrato_idx,
                    &VIB_OPTS,
                    102.0,
                    accent_synth(),
                ) {
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::Layer(sf as u8),
                        SynthParam::VibratoMode(VIB_MODES[v.tabs.vibrato_idx]),
                    )));
                    modern.dirty = true;
                }
                ui.add_space(2.0);
                const PRIO_OPTS: [(&str, usize); 3] =
                    [("Prio: Last", 0), ("Prio: Low", 1), ("Prio: High", 2)];
                const PRIO_MODES: [NotePriority; 3] =
                    [NotePriority::Off, NotePriority::Lo, NotePriority::Hi];
                if modern_select(
                    ui,
                    "modern_synth_prio",
                    &mut v.tabs.priority_idx,
                    &PRIO_OPTS,
                    102.0,
                    accent_synth(),
                ) {
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::Layer(sf as u8),
                        SynthParam::Priority(PRIO_MODES[v.tabs.priority_idx]),
                    )));
                    modern.dirty = true;
                }
            });
        });
    });

    sub_panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("FILTER")
                    .size(9.0)
                    .strong()
                    .color(text_muted()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (lbl, fm) in [
                    ("HP", FilterModel::HighPass),
                    ("BP", FilterModel::BandPass),
                    ("Ladder", FilterModel::Ladder24),
                    ("LP24", FilterModel::Lp24),
                    ("LP12", FilterModel::Lp12),
                ] {
                    let picked = v.filter_model == fm && !v.tabs.filter.lp_hp;
                    if chip_button(ui, lbl, picked, accent_synth()).clicked() {
                        v.filter_model = fm;
                        v.tabs.filter.lp_hp = false;
                        v.tabs.filter.on = true;
                        audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                            SynthTarget::Layer(sf as u8),
                            SynthParam::FilterModel(fm),
                        )));
                        modern.dirty = true;
                    }
                }
            });
        });
        ui.add_space(6.0);
        spaced_knob_row(ui, 3, 50.0, |ui| {
            if arc_knob(
                ui,
                "Cutoff",
                &mut v.cutoff,
                20.0,
                20000.0,
                8000.0,
                "Hz",
                accent_synth(),
                30.0,
                morph,
            ) {
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::Cutoff(v.cutoff),
                )));
                // The cutoff edit turns the engine filter on; the chip (and the plugin's
                // Filter On parameter) follow.
                if !v.tabs.filter.on {
                    v.tabs.filter.on = true;
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::Layer(sf as u8),
                        SynthParam::FilterOn(true),
                    )));
                }
                modern.dirty = true;
            }
            if arc_knob(
                ui,
                if v.tabs.filter.lp_hp {
                    "Freq HP"
                } else {
                    "Res"
                },
                &mut v.resonance,
                0.0,
                1.0,
                0.28,
                "%",
                accent_synth(),
                30.0,
                morph,
            ) {
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::Resonance(v.resonance),
                )));
                modern.dirty = true;
            }
            if arc_knob(
                ui,
                "Osc Env",
                &mut v.tabs.osc_env_amt,
                -1.0,
                1.0,
                0.18,
                "%",
                accent_synth(),
                30.0,
                morph,
            ) {
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::OscEnvAmount(v.tabs.osc_env_amt),
                )));
                modern.dirty = true;
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::bays::synth::testing::paints;

    #[test]
    fn it_names_the_four_oscillator_modes() {
        let text = paints(show);
        for mode in ["Analog", "Wavetbl", "FM", "Sample", "FILTER"] {
            assert!(text.iter().any(|t| t == mode), "{mode}");
        }
    }
}
