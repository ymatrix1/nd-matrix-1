//! Filter envelope, velocity and KBD TRK of the focused layer (manual p.31-33).

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::bays::sub_panel;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_filter::{knob_label, knob_secs};
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{ACCENT_SYNTH, TEXT_MUTED};
use crate::modern_ui::widgets::{arc_knob, arc_knob_shown, chip_button};
use egui::Ui;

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
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("KBD TRK")
                    .size(9.0)
                    .strong()
                    .color(TEXT_MUTED),
            );
            for (k, label) in (0u8..).zip(KBD_TRACK) {
                if chip_button(ui, label, f.kb_track == k, ACCENT_SYNTH).clicked() {
                    f.kb_track = k;
                    send(modern, SynthParam::KbTrack(k));
                }
            }
            if chip_button(ui, "Vel", f.velocity, ACCENT_SYNTH)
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
                ACCENT_SYNTH,
                25.0,
                morph,
            ) {
                send(modern, SynthParam::FilterEnvAmount(f.env_amt));
            }
            for (stage, (label, param)) in STAGES.into_iter().enumerate() {
                let knob = &mut f.env_knobs[stage];
                let shown = knob_label(stage, *knob);
                let mut at = f32::from(*knob);
                if arc_knob_shown(
                    ui,
                    label,
                    &mut at,
                    (0.0, 127.0, 0.0),
                    ("", Some(&shown)),
                    ACCENT_SYNTH,
                    25.0,
                    false,
                ) {
                    *knob = at.round().clamp(0.0, 127.0) as u8;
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
            "KBD TRK", "Vel", "Env Amt", "F.Env A", "F.Env D", "F.Env R", "2/3",
        ] {
            assert!(text.iter().any(|t| t == label), "{label}: {text:?}");
        }
    }
}
