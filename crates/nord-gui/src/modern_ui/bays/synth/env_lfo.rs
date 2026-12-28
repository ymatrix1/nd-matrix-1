//! Env & LFO sub-tab.

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::bays::sub_panel;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_arp::DIVISIONS;
use crate::modern_ui::synth_env::SynthEnv;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{accent_synth, text_muted};
use crate::modern_ui::widgets::{arc_knob, chip_button};
use egui::Ui;

use super::time_knob::time_knob;
use nord_core::synth_types::{LfoDestination, LfoShape};

pub(super) fn show(
    ui: &mut Ui,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    v: &mut SynthView,
    sf: usize,
    morph: bool,
) {
    sub_panel(ui, |ui| {
        ui.label(
            egui::RichText::new("AMP & MOD ENVELOPES")
                .size(8.5)
                .strong()
                .color(text_muted()),
        );
        let layer = SynthTarget::Layer(sf as u8);
        let send = |modern: &mut ModernUiState, p: SynthParam| {
            audio.send_command(AudioCommand::Synth(SynthEdit::Param(layer, p)));
            modern.dirty = true;
        };
        ui.horizontal(|ui| {
            if time_knob(ui, "Amp A", 0, &mut v.attack) {
                send(modern, SynthParam::AmpAttack(v.attack));
            }
            if time_knob(ui, "Amp D", 1, &mut v.decay) {
                send(modern, SynthParam::AmpDecay(v.decay));
            }
            if time_knob(ui, "Amp R", 2, &mut v.release) {
                send(modern, SynthParam::AmpRelease(v.release));
            }
            if time_knob(ui, "Mod A", 0, &mut v.tabs.mod_atk) {
                send(modern, SynthParam::OscEnvAttack(v.tabs.mod_atk));
            }
            if time_knob(ui, "Mod D", 1, &mut v.tabs.mod_dec) {
                send(modern, SynthParam::OscEnvDecay(v.tabs.mod_dec));
            }
            if time_knob(ui, "Mod R", 2, &mut v.tabs.env.mod_rel) {
                send(modern, SynthParam::OscEnvRelease(v.tabs.env.mod_rel));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("AMP VEL")
                    .size(8.5)
                    .strong()
                    .color(text_muted()),
            );
            for (setting, label) in (0u8..).zip(["Off", "1", "2", "3"]) {
                let on = v.tabs.env.amp_velocity == setting;
                if chip_button(ui, label, on, accent_synth()).clicked() {
                    v.tabs.env.amp_velocity = setting;
                    let amount = SynthEnv::amp_velocity_amount(setting);
                    send(modern, SynthParam::AmpVelocity(amount));
                }
            }
            if chip_button(ui, "Mod Vel", v.tabs.env.mod_velocity, accent_synth()).clicked() {
                v.tabs.env.mod_velocity = !v.tabs.env.mod_velocity;
                send(modern, SynthParam::OscEnvVelocity(v.tabs.env.mod_velocity));
            }
        });
    });
    sub_panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("LFO")
                    .size(8.5)
                    .strong()
                    .color(text_muted()),
            );
            let shapes = [
                ("Tri", LfoShape::Triangle),
                ("Saw", LfoShape::Saw),
                ("Sqr", LfoShape::Square),
                ("S&H", LfoShape::SampleAndHold),
            ];
            for (i, (lbl, shp)) in shapes.iter().enumerate() {
                if chip_button(ui, lbl, v.tabs.lfo_shape_idx == i, accent_synth()).clicked() {
                    v.tabs.lfo_shape_idx = i;
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::Layer(sf as u8),
                        SynthParam::LfoShape(*shp),
                    )));
                    modern.dirty = true;
                }
            }
            let dests = [
                ("Flt", LfoDestination::FilterCutoff),
                ("Osc", LfoDestination::OscPitch),
                ("Ctrl", LfoDestination::OscCtrl),
            ];
            for (i, (lbl, dst)) in dests.iter().enumerate() {
                if chip_button(ui, lbl, v.tabs.lfo_dest_idx == i, accent_synth()).clicked() {
                    v.tabs.lfo_dest_idx = i;
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::Layer(sf as u8),
                        SynthParam::LfoDest(*dst),
                    )));
                    modern.dirty = true;
                }
            }
            if chip_button(ui, "Sync", v.tabs.lfo_sync, accent_synth()).clicked() {
                v.tabs.lfo_sync = !v.tabs.lfo_sync;
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::LfoClockSync(v.tabs.lfo_sync),
                )));
                modern.dirty = true;
            }
            if v.tabs.lfo_sync {
                let shown = v.tabs.arp.lfo_division;
                let at = shown.unwrap_or(4).min(9);
                let step = |up: bool| {
                    if up {
                        (at + 1).min(9)
                    } else {
                        at.saturating_sub(1)
                    }
                };
                let mut picked = None;
                if chip_button(ui, "<", false, accent_synth()).clicked() {
                    picked = Some(step(false));
                }
                ui.label(shown.map_or("Prog", |d| DIVISIONS[usize::from(d.min(9))]));
                if chip_button(ui, ">", false, accent_synth()).clicked() {
                    picked = Some(step(true));
                }
                if let Some(division) = picked {
                    v.tabs.arp.lfo_division = Some(division);
                    // The host sync flag takes the division over a program's own.
                    for p in [
                        SynthParam::LfoDivision(division),
                        SynthParam::LfoClockSync(true),
                    ] {
                        audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                            SynthTarget::Layer(sf as u8),
                            p,
                        )));
                    }
                    modern.dirty = true;
                }
            }
        });
        ui.horizontal(|ui| {
            if arc_knob(
                ui,
                "Rate",
                &mut v.tabs.lfo_rate,
                0.0,
                1.0,
                0.42,
                "%",
                accent_synth(),
                24.0,
                morph,
            ) {
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::LfoRate(0.1 + v.tabs.lfo_rate * 19.9),
                )));
                modern.dirty = true;
            }
            if arc_knob(
                ui,
                "Amt",
                &mut v.tabs.lfo_amt,
                0.0,
                1.0,
                0.22,
                "%",
                accent_synth(),
                24.0,
                morph,
            ) {
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::LfoAmount(v.tabs.lfo_amt),
                )));
                modern.dirty = true;
            }
            if chip_button(ui, "Env->Pitch", v.tabs.mod_to_pitch, accent_synth()).clicked() {
                v.tabs.mod_to_pitch = !v.tabs.mod_to_pitch;
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::OscEnvToPitch(v.tabs.mod_to_pitch),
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
    fn it_heads_the_envelopes() {
        assert!(paints(show).iter().any(|t| t == "AMP & MOD ENVELOPES"));
    }
}
