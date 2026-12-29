//! Filter envelope, velocity and KBD TRK of the focused layer (manual p.31-33).

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::bays::sub_panel;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_filter::knob_secs;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{accent_synth, text_muted};
use crate::modern_ui::widgets::{arc_knob, chip_button};
use egui::Ui;
use nord_core::synth::FilterModel;

use super::time_knob::time_knob_position;

/// KBD TRK chips in stored order (manual p.32).
const KBD_TRACK: [&str; 4] = ["Off", "1/3", "2/3", "1:1"];

type Stage = (&'static str, fn(f32) -> SynthParam);

const STAGES: [Stage; 3] = [
    ("F.Env A", SynthParam::FilterEnvAttack),
    ("F.Env D", SynthParam::FilterEnvDecay),
    ("F.Env R", SynthParam::FilterEnvRelease),
];

pub(super) fn show(
    ui: &mut Ui,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    v: &mut SynthView,
    sf: usize,
    morph: bool,
) {
    let send = |modern: &mut ModernUiState, p: SynthParam| {
        audio.send_command(AudioCommand::Synth(SynthEdit::Param(
            SynthTarget::Layer(sf as u8),
            p,
        )));
        modern.dirty = true;
    };
    let f = &mut v.tabs.filter;
    sub_panel(ui, |ui| {
        let caption = |ui: &mut Ui, text: &str| {
            ui.label(
                egui::RichText::new(text)
                    .size(9.0)
                    .strong()
                    .color(text_muted()),
            );
        };
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Filter On", f.on, accent_synth()).clicked() {
                f.on = !f.on;
                send(modern, SynthParam::FilterOn(f.on));
            }
            if chip_button(ui, "LP+HP", f.lp_hp, accent_synth())
                .on_hover_text("Cutoff is the low pass, Res is the high pass frequency")
                .clicked()
            {
                f.lp_hp = !f.lp_hp;
                f.on |= f.lp_hp;
                if f.lp_hp {
                    v.filter_model = FilterModel::Lp12;
                }
                send(modern, SynthParam::FilterLpHp(f.lp_hp));
            }
            caption(ui, "KBD TRK");
            for (k, label) in (0u8..).zip(KBD_TRACK) {
                if chip_button(ui, label, f.kb_track == k, accent_synth()).clicked() {
                    f.kb_track = k;
                    send(modern, SynthParam::KbTrack(k));
                }
            }
            // its own switch, not a fifth tracking amount
            ui.separator();
            caption(ui, "F.ENV");
            if chip_button(ui, "Vel", f.velocity, accent_synth())
                .on_hover_text("Velocity scales the filter envelope")
                .clicked()
            {
                f.velocity = !f.velocity;
                let amount = if f.velocity { 1.0 } else { 0.0 };
                send(modern, SynthParam::FilterEnvVelocity(amount));
            }
        });
        ui.horizontal(|ui| {
            if arc_knob(
                ui,
                "Env Amt",
                &mut f.env_amt,
                0.0,
                1.0,
                0.0,
                "%",
                accent_synth(),
                25.0,
                morph,
            ) {
                send(modern, SynthParam::FilterEnvAmount(f.env_amt));
            }
            for (stage, (label, param)) in STAGES.into_iter().enumerate() {
                let knob = &mut f.env_knobs[stage];
                if time_knob_position(ui, label, stage, knob) {
                    send(modern, param(knob_secs(stage, *knob)));
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::bays::synth::testing::paints;

    #[test]
    fn it_names_the_filter_envelope_and_keyboard_tracking() {
        let text = paints(show);
        for label in [
            "Filter On",
            "LP+HP",
            "KBD TRK",
            "Vel",
            "Env Amt",
            "F.Env A",
            "F.Env D",
            "F.Env R",
            "2/3",
        ] {
            assert!(text.iter().any(|t| t == label), "{label}: {text:?}");
        }
    }

    /// Unmarked, the velocity switch reads as a fifth KBD TRK option.
    #[test]
    fn velocity_has_its_own_caption_after_the_keyboard_tracking_chips() {
        let text = paints(show);
        let at = |label: &str| text.iter().position(|t| t == label);
        let (last, caption, vel) = (at("1:1"), at("F.ENV"), at("Vel"));
        assert!(caption.is_some(), "{text:?}");
        assert!(last < caption && caption < vel, "{text:?}");
    }
}
