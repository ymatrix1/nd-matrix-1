//! Arp / Gate mode, direction, rate and range of the focused layer (manual p.35-36).

use crate::audio::{AudioCommand, AudioHandle, PatternParam, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_arp::DIVISIONS;
use crate::modern_ui::synth_tabs::SynthTabs;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{accent_synth, text_muted};
use crate::modern_ui::widgets::{arc_knob, arc_knob_shown, chip_button};
use egui::Ui;
use nord_core::synth_types::ArpMode;

/// The Arp mode of a direction.
fn arp_mode(direction: u8) -> ArpMode {
    match direction {
        1 => ArpMode::Down,
        2 => ArpMode::UpDown,
        3 => ArpMode::Random,
        _ => ArpMode::Up,
    }
}

fn is_arp(mode: ArpMode) -> bool {
    !matches!(mode, ArpMode::Poly | ArpMode::Gate)
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(8.5)
            .strong()
            .color(text_muted()),
    );
}

/// Range in thirds of an octave above one, `0..=9`.
fn range_thirds(t: &SynthTabs) -> u8 {
    ((t.arp_range_oct.clamp(1, 4) - 1) * 3 + t.arp.range_extra).min(9)
}

fn range_label(thirds: u8) -> String {
    let frac = ["", " 1/3", " 2/3"][usize::from(thirds % 3)];
    format!("{}{frac} oct", 1 + thirds / 3)
}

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
    let t = &mut v.tabs;
    ui.horizontal_wrapped(|ui| {
        let kinds = [
            ("Arp", arp_mode(t.arp.direction)),
            ("Poly", ArpMode::Poly),
            ("Gate", ArpMode::Gate),
        ];
        for (label, mode) in kinds {
            let on = if label == "Arp" {
                is_arp(t.arp_mode)
            } else {
                t.arp_mode == mode
            };
            if chip_button(ui, label, on, accent_synth()).clicked() {
                t.arp_mode = mode;
                // Poly walks the direction, so the layer has it whether or not the arp runs.
                send(modern, SynthParam::ArpDirection(t.arp.direction));
                if t.arp_run {
                    send(modern, SynthParam::ArpMode(mode));
                }
            }
        }
        caption(ui, "DIR");
        for (d, label) in (0u8..).zip(["Up", "Down", "Up/Dn", "Rnd"]) {
            if chip_button(ui, label, t.arp.direction == d, accent_synth()).clicked() {
                t.arp.direction = d;
                send(modern, SynthParam::ArpDirection(d));
                if is_arp(t.arp_mode) {
                    t.arp_mode = arp_mode(d);
                    if t.arp_run {
                        send(modern, SynthParam::ArpMode(t.arp_mode));
                    }
                }
            }
        }
        if chip_button(ui, "Zig Zag", t.arp.zigzag, accent_synth()).clicked() {
            t.arp.zigzag = !t.arp.zigzag;
            send(
                modern,
                SynthParam::Pattern(PatternParam::Zigzag(t.arp.zigzag)),
            );
        }
        if chip_button(ui, "Pattern", t.arp.pattern_on, accent_synth()).clicked() {
            t.arp.pattern_on = !t.arp.pattern_on;
            send(modern, SynthParam::PatternOn(t.arp.pattern_on));
        }
        if chip_button(ui, "Hold Excl", t.arp.hold_exclude, accent_synth())
            .on_hover_text("KB HOLD skips this layer")
            .clicked()
        {
            t.arp.hold_exclude = !t.arp.hold_exclude;
            send(modern, SynthParam::KbHoldExclude(t.arp.hold_exclude));
        }
    });
    ui.horizontal(|ui| {
        if t.arp_mst_clk {
            caption(ui, "CLOCK");
            if chip_button(ui, "<", false, accent_synth()).clicked() && t.arp.division > 0 {
                t.arp.division -= 1;
                send(modern, SynthParam::ArpDivision(t.arp.division));
            }
            ui.label(DIVISIONS[usize::from(t.arp.division.min(9))]);
            if chip_button(ui, ">", false, accent_synth()).clicked() && t.arp.division < 9 {
                t.arp.division += 1;
                send(modern, SynthParam::ArpDivision(t.arp.division));
            }
        } else if arc_knob(
            ui,
            "Rate",
            &mut t.arp.rate_bpm,
            20.0,
            300.0,
            120.0,
            "bpm",
            accent_synth(),
            24.0,
            false,
        ) {
            send(modern, SynthParam::ArpRate(t.arp.rate_bpm));
        }
        if t.arp_mode == ArpMode::Gate {
            if arc_knob(
                ui,
                "Gate Env",
                &mut t.arp.gate_env,
                0.0,
                1.0,
                0.5,
                "%",
                accent_synth(),
                24.0,
                false,
            ) {
                send(modern, SynthParam::GateEnv(t.arp.gate_env));
            }
        } else {
            let thirds = range_thirds(t);
            let shown = range_label(thirds);
            let mut at = f32::from(thirds);
            if arc_knob_shown(
                ui,
                "Range",
                &mut at,
                (0.0, 9.0, 0.0),
                ("", Some(&shown)),
                accent_synth(),
                24.0,
                false,
            ) {
                let thirds = at.round().clamp(0.0, 9.0) as u8;
                t.arp_range_oct = 1 + thirds / 3;
                t.arp.range_extra = thirds % 3;
                send(modern, SynthParam::ArpRange(t.arp_range_oct));
                let extra = PatternParam::RangeThirds(t.arp.range_extra);
                send(modern, SynthParam::Pattern(extra));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::bays::synth::testing::paints;
    use crate::modern_ui::synth_arp::SynthArp;

    #[test]
    fn it_names_the_modes_directions_and_switches() {
        let text = paints(|ui, modern, audio, v, sf, _| show(ui, modern, audio, v, sf));
        for label in [
            "Arp", "Poly", "Gate", "Up/Dn", "Rnd", "Zig Zag", "Pattern", "Range",
        ] {
            assert!(text.iter().any(|t| t == label), "{label}: {text:?}");
        }
    }

    #[test]
    fn the_range_reads_in_thirds_of_an_octave() {
        assert_eq!(range_label(0), "1 oct");
        assert_eq!(range_label(4), "2 1/3 oct");
        assert_eq!(range_label(9), "4 oct");
        let mut t = SynthTabs::default();
        t.arp = SynthArp {
            range_extra: 2,
            ..t.arp
        };
        t.arp_range_oct = 2;
        assert_eq!(range_thirds(&t), 5);
    }
}
