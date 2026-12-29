//! Arp / Gate sub-tab: run modes, octave range and the step pattern.

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::arp_pattern::ArpPattern;
use crate::modern_ui::bays::sub_panel;
use crate::modern_ui::components::{classify, Class};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{accent_synth, dim_accent, raw_border_subtle, raw_inset, text_muted};
use crate::modern_ui::widgets::chip_button;
use egui::{Stroke, Ui};
use nord_core::synth::{PatternPan, PATTERN_MAX_STEPS};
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
            if chip_button(ui, "Run", v.tabs.arp_run, accent_synth()).clicked() {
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
            if chip_button(ui, "KB Sync", v.tabs.arp_kb_sync, accent_synth()).clicked() {
                v.tabs.arp_kb_sync = !v.tabs.arp_kb_sync;
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::KbSync(v.tabs.arp_kb_sync),
                )));
                modern.dirty = true;
            }
            if chip_button(ui, "Mst Clk", v.tabs.arp_mst_clk, accent_synth()).clicked() {
                v.tabs.arp_mst_clk = !v.tabs.arp_mst_clk;
                audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                    SynthTarget::Layer(sf as u8),
                    SynthParam::ArpClockSync(v.tabs.arp_mst_clk),
                )));
                modern.dirty = true;
            }
        });
        if pattern_rows(ui, &mut v.tabs.arp_pattern, sf, audio) {
            modern.dirty = true;
        }
        super::arp_menu::show(ui, modern, audio, v, sf);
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
                .color(text_muted()),
        );
        if chip_button(ui, "-", false, accent_synth()).clicked() {
            edits = pattern.turn_preset(-1);
        }
        let dial = pattern.dial_value();
        let text = if dial == 0 {
            "PRESET 0 (CUSTOM)".to_owned()
        } else {
            format!("PRESET {dial}")
        };
        ui.label(egui::RichText::new(text).size(9.5).color(accent_synth()));
        if chip_button(ui, "+", false, accent_synth()).clicked() {
            edits = pattern.turn_preset(1);
        }
    });
    // Which value of a step the grid shows and edits (ARP menu pages 3 to 5).
    let page_id = ui.id().with("arp_step_page");
    let page = ui.data(|d| d.get_temp::<usize>(page_id).unwrap_or(0));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().button_padding.x = 0.0;
        for i in 0..PATTERN_MAX_STEPS {
            let shown = pattern.shown();
            let in_len = i < usize::from(shown.len);
            let on = in_len && shown.gate[i] > 0;
            let fill = if on {
                dim_accent(accent_synth(), 120)
            } else {
                raw_inset()
            };
            let stroke = if on {
                accent_synth()
            } else {
                raw_border_subtle()
            };
            let code = match (in_len, page) {
                (false, _) => String::new(),
                (true, 1) => if shown.accent[i] { "▲" } else { "." }.to_owned(),
                (true, 2) => match shown.pan[i] {
                    PatternPan::Left => "L",
                    PatternPan::Center => "C",
                    PatternPan::Right => "R",
                }
                .to_owned(),
                (true, _) => pattern.step_code(i),
            };
            let cell = egui::Button::new(egui::RichText::new(code).size(9.0))
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, stroke))
                .corner_radius(crate::modern_ui::theme::corner(3))
                .min_size(egui::vec2(14.0, 22.0));
            let cell = ui.add_enabled(in_len, cell);
            classify(ui, &cell, Class::Chip);
            if cell.clicked() {
                edits = match page {
                    1 => pattern.toggle_accent(i),
                    2 => pattern.cycle_pan(i),
                    _ => pattern.cycle_step(i),
                };
            }
        }
    });
    ui.horizontal(|ui| {
        let len = pattern.shown().len;
        if chip_button(ui, "Len -", false, accent_synth()).clicked() {
            edits = pattern.set_len(len.saturating_sub(1));
        }
        ui.label(egui::RichText::new(format!("{len}")).size(9.5));
        if chip_button(ui, "Len +", false, accent_synth()).clicked() {
            edits = pattern.set_len(len + 1);
        }
        let label = ["Step: Gate", "Step: Accent", "Step: Pan"][page.min(2)];
        if chip_button(ui, label, false, accent_synth()).clicked() {
            ui.data_mut(|d| d.insert_temp(page_id, (page + 1) % 3));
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
    fn it_offers_the_step_pages_and_the_length() {
        let text = paints(show);
        for label in ["Step: Gate", "Len -", "Len +"] {
            assert!(text.iter().any(|t| t == label), "{label}: {text:?}");
        }
    }
}
