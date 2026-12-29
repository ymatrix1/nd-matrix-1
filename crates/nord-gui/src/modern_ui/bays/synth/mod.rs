//! Synth engine bay (Violet): 3 layers, live scope, Osc & Filter / Env & LFO / Arp & Gate tabs.

mod arp;
mod arp_menu;
mod env_lfo;
mod extern_row;
mod filter_env;
mod osc_filter;
mod strip;
mod time_knob;
mod voice_row;

use super::{bay_card, header};
use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::state::{BrowserScope, ModernUiState, SynthSubTab};
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::theme::{accent_fx, accent_synth};
use crate::modern_ui::widgets::{chip_button, power_button, synth_scope};
use crate::modern_ui::zones::Section;
use crate::panel::Stage4PanelState;
use egui::Ui;
use nord_core::synth::SynthOscMode;

/// Sound line of a layer without a named sample: oscillator mode and, for Analog, the waveform.
fn sound_title(v: &SynthView) -> String {
    match v.osc_mode {
        SynthOscMode::Analog => format!("Analog · {:?}", v.waveform),
        mode => format!("{mode:?}"),
    }
}

pub fn render_synth_bay(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    let morph = modern.morph_assign_source.is_some();
    let sf = modern.kb.focus(Section::Synth);
    let mut v = if sf == 0 {
        SynthView::from_state(state, modern)
    } else {
        modern.synth_view[sf - 1]
    };
    bay_card(ui, accent_synth(), |ui| {
        let mut section_on = state.synth_a_active || state.synth_b_active || state.synth_c_active;
        ui.horizontal(|ui| {
            if power_button(ui, &mut section_on, accent_synth()).clicked() {
                state.synth_a_active = section_on;
                if !section_on {
                    state.synth_b_active = false;
                    state.synth_c_active = false;
                }
                audio.send_command(AudioCommand::SetLayerActive(4, state.synth_a_active));
                audio.send_command(AudioCommand::SetLayerActive(5, state.synth_b_active));
                audio.send_command(AudioCommand::SetLayerActive(6, state.synth_c_active));
            }
            ui.label(
                egui::RichText::new("SYNTH")
                    .size(10.5)
                    .strong()
                    .color(accent_synth()),
            );
            let sname = state
                .sample_name(sf)
                .map(str::to_owned)
                .unwrap_or_else(|| sound_title(&v));
            if header::sound_header(ui, "synth", &sname, accent_synth(), |ui| {
                if chip_button(ui, "FX", state.fx_focus == 2, accent_fx()).clicked() {
                    crate::modern_ui::fx_modes::leave_modes_and_send(state, audio);
                    state.fx_focus = 2;
                }
                if super::init_chip(ui, state, audio, Section::Synth, sf, accent_synth()) {
                    v = SynthView::default();
                    // Layer Init also restores the level.
                    *[
                        &mut state.synth_a_level,
                        &mut state.synth_b_level,
                        &mut state.synth_c_level,
                    ][sf] = 0.8;
                }
                let synth_solo =
                    (state.synth_a_active || state.synth_b_active || state.synth_c_active)
                        && !state.organ_a_active
                        && !state.organ_b_active
                        && !state.piano_a_active
                        && !state.piano_b_active;
                if chip_button(ui, "S", synth_solo, accent_synth())
                    .on_hover_text("Solo Synth section")
                    .clicked()
                {
                    super::apply_solo(state, audio, Section::Synth);
                }
                if chip_button(ui, "Hold", modern.synth_kb_hold, accent_synth()).clicked() {
                    modern.synth_kb_hold = !modern.synth_kb_hold;
                    audio.send_command(AudioCommand::Synth(SynthEdit::Param(
                        SynthTarget::All,
                        SynthParam::KbHold(modern.synth_kb_hold),
                    )));
                    modern.dirty = true;
                }
            }) {
                modern.browser_open = true;
                modern.browser_scope = BrowserScope::Synth;
            }
        });
        ui.separator();

        ui.scope(|ui| {
            if !(state.synth_a_active || state.synth_b_active || state.synth_c_active) {
                ui.multiply_opacity(0.42);
            }
            ui.horizontal_top(|ui| {
                strip::show(ui, state, modern, audio, &mut v, sf);

                // Synth Main Content
                ui.vertical(|ui| {
                    let title = sound_title(&v);
                    synth_scope(ui, v.cutoff, v.resonance, v.detune, &title);

                    // Sub-Tab Switcher
                    ui.horizontal(|ui| {
                        for (lbl, tab) in [
                            ("Osc & Filter", SynthSubTab::OscFilter),
                            ("Env & LFO", SynthSubTab::EnvLfo),
                            ("Arp / Gate", SynthSubTab::ArpGate),
                        ] {
                            if chip_button(ui, lbl, modern.synth_sub_tab == tab, accent_synth())
                                .clicked()
                            {
                                modern.synth_sub_tab = tab;
                            }
                        }
                        ui.separator();
                        extern_row::show(ui, state, modern, audio, sf);
                    });

                    let tab = match modern.synth_sub_tab {
                        SynthSubTab::OscFilter => osc_filter::show,
                        SynthSubTab::EnvLfo => env_lfo::show,
                        SynthSubTab::ArpGate => arp::show,
                    };
                    tab(ui, modern, audio, &mut v, sf, morph);
                    if modern.synth_sub_tab == SynthSubTab::OscFilter {
                        filter_env::show(ui, modern, audio, &mut v, sf, morph);
                        voice_row::show(ui, modern, audio, &mut v, sf);
                    }
                });
            });
        });
    });
    if sf == 0 {
        v.store(state, modern);
    } else {
        modern.synth_view[sf - 1] = v;
    }
    super::layer_clipboard::run_pending(ui.ctx(), state, modern, audio);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synth_bay_renders_all_subtabs_cleanly() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        for tab in [
            SynthSubTab::OscFilter,
            SynthSubTab::EnvLfo,
            SynthSubTab::ArpGate,
        ] {
            modern.synth_sub_tab = tab;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_synth_bay(ui, &mut state, &mut modern, &audio);
                });
            });
        }
    }
}

#[cfg(test)]
mod testing {
    use super::*;

    pub(super) type Tab =
        fn(&mut Ui, &mut ModernUiState, &AudioHandle, &mut SynthView, usize, bool);

    /// The texts a sub-tab paints for a default layer A.
    pub(super) fn paints(tab: Tab) -> Vec<String> {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut v = SynthView::from_state(&state, &modern);
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default()
                .show(ctx, |ui| tab(ui, &mut modern, &audio, &mut v, 0, false));
        });
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_tab_paints_text() {
        assert!(!paints(super::env_lfo::show).is_empty());
    }
}

#[cfg(test)]
mod filter_tests;
