//! Arp / Gate sub-tab: run modes, octave range and the step pattern.

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::arp_pattern::ArpPattern;
use crate::modern_ui::bays::sub_panel;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{dim_accent, ACCENT_SYNTH, BG_INSET, BORDER_SUBTLE, TEXT_MUTED};
use crate::modern_ui::widgets::chip_button;
use egui::{CornerRadius, Stroke, Ui};
use nord_core::synth::PATTERN_MAX_STEPS;
use nord_core::synth_types::ArpMode;

pub(super) fn show(
    ui: &mut Ui,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    v: &mut SynthView,
    sf: usize,
    morph: bool,
) {
    let _ = morph;
    sub_panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if chip_button(ui, "Run", v.tabs.arp_run, ACCENT_SYNTH).clicked() {
                v.tabs.arp_run = !v.tabs.arp_run;
                let mode = if v.tabs.arp_run {
                    v.tabs.arp_mode
                } else {
                    ArpMode::Off
                };
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::ArpMode(mode),
                )));
                modern.dirty = true;
            }
            if chip_button(ui, "KB Sync", v.tabs.arp_kb_sync, ACCENT_SYNTH).clicked() {
                v.tabs.arp_kb_sync = !v.tabs.arp_kb_sync;
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::KbSync(v.tabs.arp_kb_sync),
                )));
                modern.dirty = true;
            }
            if chip_button(ui, "Mst Clk", v.tabs.arp_mst_clk, ACCENT_SYNTH).clicked() {
                v.tabs.arp_mst_clk = !v.tabs.arp_mst_clk;
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::ArpClockSync(v.tabs.arp_mst_clk),
                )));
                modern.dirty = true;
            }
            for oct in 1..=4u8 {
                if chip_button(
                    ui,
                    &format!("{oct} Oct"),
                    v.tabs.arp_range_oct == oct,
                    ACCENT_SYNTH,
                )
                .clicked()
                {
                    v.tabs.arp_range_oct = oct;
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::Layer(sf as u8),
                        SynthParam::ArpRange(oct),
                    )));
                    modern.dirty = true;
                }
            }
        });
        if pattern_rows(ui, &mut v.tabs.arp_pattern, sf, audio) {
            modern.dirty = true;
        }
    });
}

/// PRESET dial (`0` = the custom or edited pattern) and the step grid of the Arp / Gate tab.
/// Returns whether a click edited the pattern.
fn pattern_rows(ui: &mut Ui, pattern: &mut ArpPattern, layer: usize, audio: &AudioHandle) -> bool {
    let mut edits = Vec::new();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("16-STEP PATTERN / GATE")
                .size(8.5)
                .strong()
                .color(TEXT_MUTED),
        );
        if chip_button(ui, "-", false, ACCENT_SYNTH).clicked() {
            edits = pattern.turn_preset(-1);
        }
        let dial = pattern.dial_value();
        let text = if dial == 0 {
            "PRESET 0 (CUSTOM)".to_owned()
        } else {
            format!("PRESET {dial}")
        };
        ui.label(egui::RichText::new(text).size(9.5).color(ACCENT_SYNTH));
        if chip_button(ui, "+", false, ACCENT_SYNTH).clicked() {
            edits = pattern.turn_preset(1);
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().button_padding.x = 0.0;
        for i in 0..PATTERN_MAX_STEPS {
            let shown = pattern.shown();
            let in_len = i < usize::from(shown.len);
            let on = in_len && shown.gate[i] > 0;
            let fill = if on {
                dim_accent(ACCENT_SYNTH, 120)
            } else {
                BG_INSET
            };
            let stroke = if on { ACCENT_SYNTH } else { BORDER_SUBTLE };
            let code = if in_len {
                pattern.step_code(i)
            } else {
                String::new()
            };
            let cell = egui::Button::new(egui::RichText::new(code).size(9.0))
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, stroke))
                .corner_radius(CornerRadius::same(3))
                .min_size(egui::vec2(14.0, 22.0));
            if ui.add_enabled(in_len, cell).clicked() {
                edits = pattern.cycle_step(i);
            }
        }
    });
    let edited = !edits.is_empty();
    for p in edits {
        audio.send_command(AudioCommand::Synth(SynthEdit::Param(
            SynthTarget::Layer(layer as u8),
            p,
        )));
    }
    edited
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::bays::synth::testing::paints;

    #[test]
    fn it_offers_four_octave_ranges() {
        let text = paints(show);
        for n in 1..=4 {
            assert!(text.contains(&format!("{n} Oct")), "{n}");
        }
    }
}
