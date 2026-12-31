//! Refreshes the values the Modern UI keeps itself when a program loads.
//!
//! `Stage4PanelState::apply_program` fills the panel fields, but the Synth LFO / Mod Env / Arp tab
//! values, the Master Clock pill, the FX chips and every layer-B / layer-C control live in
//! [`ModernUiState`] (no panel field backs them), so they kept the previous program's values.
//! `apply_program` stores the program and bumps `program_seq`; [`ModernUiState::sync_program`]
//! copies the stored values once per load. A Preset Library load leaves `pending_preset`, from which
//! the same call refreshes Organ B, Piano B and Synth B / C.
//!
//! Layer A of each section stays in the panel state (and, for the Synth tabs, the flat fields of
//! [`ModernUiState`]); layers B and C are mirrored here: Synth B and C (`synth_view[0..2]`),
//! Organ B (`organ_view_b`) and Piano B (`piano_view_b`). The FX chips mirror the chain
//! `apply_program` mirrors (the primary section's layer A chain). The 16 arpeggiator step chips
//! are not mirrored: they send no step, only `PatternOn`.

use super::layer_views::{OrganView, PianoView};
use super::program_mirror_panel::{mirror_stored_menus, show_engine_menus};
use super::state::ModernUiState;
use super::synth_tabs::SynthTabs;
use super::synth_view::SynthView;
use super::zones::Section;
use crate::audio::control::EngineMenus;

const SECTIONS: [Section; 3] = [Section::Organ, Section::Piano, Section::Synth];
use crate::panel::Stage4PanelState;
use nord_core::cbin::{ProgramDecoded, SectionPreset};
use nord_core::morph::LayerId;
use nord_core::synth::SynthOscMode;

impl ModernUiState {
    /// Keeps the menus and the Extern row on the engine when they change without a program load:
    /// a Live or stored recall, Undo, Redo or Paste. `engine` is the control thread's view (`None`
    /// in the plugin, whose menus read the host parameters).
    pub fn follow_engine_menus(
        &mut self,
        state: &mut Stage4PanelState,
        engine: Option<EngineMenus>,
    ) {
        let Some(engine) = engine else {
            return;
        };
        if self.seen_menus.replace(engine) != Some(engine) {
            show_engine_menus(state, &engine);
        }
    }

    /// Mirrors the program stored by `Stage4PanelState::apply_program` once per load, then the
    /// Synth B / C sample picks (`synth_sample_picks`).
    ///
    /// Also points the panel's shared Piano type, timbre and touch at layer A: `apply_program`
    /// shows the focused layer there, but the Modern UI keeps layer A in the panel state and layer
    /// B in `piano_view_b`.
    pub fn sync_program(&mut self, state: &mut Stage4PanelState) {
        self.mirror_program_load(state);
        self.track_scene(state);
        if let Some((preset, single)) = state.pending_preset.take() {
            self.keep_views(state);
            self.mirror_preset(state, &preset, single);
        }
        // A sample preset switches the filter Off (manual p.29).
        for (layer, off) in state.synth_sample_bypass.iter_mut().enumerate() {
            if std::mem::take(off) {
                match layer {
                    0 => self.synth_filter.on = false,
                    n => self.synth_view[n - 1].tabs.filter.on = false,
                }
            }
        }
        // Last: a sample picked since the load switched its layer to Sample mode.
        for (view, picked) in self
            .synth_view
            .iter_mut()
            .zip(&mut state.synth_sample_picks)
        {
            if std::mem::take(picked) {
                view.osc_mode = SynthOscMode::Sample;
            }
        }
    }

    /// Copies the layer B / C controls of a loaded section preset (a single-layer load takes layer
    /// A of the file into the chosen layer). Of Synth A only the arp pattern is mirrored here (the
    /// step grid writes it back); its other controls follow only as far as `apply_section_preset`
    /// sets the panel fields.
    fn mirror_preset(
        &mut self,
        state: &mut Stage4PanelState,
        preset: &SectionPreset,
        single: Option<LayerId>,
    ) {
        match preset {
            SectionPreset::Organ(o) => self.organ_view_b = OrganView::from_decoded_b(o),
            SectionPreset::Piano(p) => {
                if single != Some(LayerId::PianoB) {
                    PianoView::from_decoded(&p.layer_a).store(state, self);
                }
                match single {
                    Some(LayerId::PianoB) => {
                        self.piano_view_b = PianoView::from_decoded(&p.layer_a)
                    }
                    Some(_) => {}
                    None => self.piano_view_b = PianoView::from_decoded(&p.layer_b),
                }
            }
            SectionPreset::Synth(s) => {
                if matches!(single, None | Some(LayerId::SynthA)) {
                    let mut pattern = self.arp_pattern;
                    pattern.load(&s.layer_a);
                    if state.sync_knobs_on_program_load {
                        SynthView::from_decoded(&s.layer_a).store(state, self);
                    }
                    self.arp_pattern = pattern;
                }
                let layers = match single {
                    Some(LayerId::SynthB) => vec![(0, &s.layer_a)],
                    Some(LayerId::SynthC) => vec![(1, &s.layer_a)],
                    Some(_) => Vec::new(),
                    None => vec![(0, &s.layer_b), (1, &s.layer_c)],
                };
                for (i, l) in layers {
                    let mut pattern = self.synth_view[i].tabs.arp_pattern;
                    pattern.load(l);
                    self.synth_view[i] = SynthView::from_decoded(l);
                    self.synth_view[i].tabs.arp_pattern = pattern;
                }
            }
        }
    }

    fn mirror_program_load(&mut self, state: &mut Stage4PanelState) {
        if self.seen_program_seq == state.program_seq {
            return;
        }
        self.seen_program_seq = state.program_seq;
        if let Some(prog) = state.loaded_program.clone() {
            PianoView::from_decoded(&prog.piano.layer_a).store(state, self);
            // KB Zone LEDs of the seven layers (manual p.39). Aux KB is not stored.
            let split = prog.global.split_enabled;
            let points = prog.global.split_zone_enabled.map(|z| z && split);
            self.kb.load_zones(
                prog.global
                    .kb_zone
                    .map(|code| nord_core::engine::zone_leds_for(code, points)),
            );
            self.synth_sus = prog.global.synth_sustain.contains(&true);
            // The engine keeps its scene across a load.
            if self.scene_ii {
                let shown = layer_mask(state);
                set_layer_mask(state, state.scene_other);
                state.scene_other = shown;
            }
            self.scene_seen = Some(layer_mask(state));
            self.kb.forget_press();
            self.load_focus(prog.layer_focus(self.scene_ii));
            self.focus_other = prog.layer_focus(!self.scene_ii);
            self.mirror_program(&prog, state.sync_knobs_on_program_load);
            mirror_stored_menus(state, &prog);
            if state.program_performance || state.program_kb_hold {
                // the Hold chip keeps its own flag
                self.synth_kb_hold = prog.global.performance.kb_hold;
                let follows = prog.global.performance.synth_hold_layer;
                self.synth_arp.hold_exclude = !follows[0];
                for (view, follows) in self.synth_view.iter_mut().zip(&follows[1..]) {
                    view.tabs.arp.hold_exclude = !follows;
                }
            }
        }
    }

    /// Carries layer ON clicks into the other Layer Scene: the layer buttons switch a layer in
    /// both scenes (`AudioCommand::SetLayerActive`).
    fn track_scene(&mut self, state: &mut Stage4PanelState) {
        let now = layer_mask(state);
        if let Some(seen) = self.scene_seen {
            let changed = now ^ seen;
            state.scene_other = (state.scene_other & !changed) | (now & changed);
        }
        self.scene_seen = Some(now);
    }

    /// Shows the layer buttons of Layer Scene I or II (the engine switches on `LayerScene2`).
    pub fn show_scene(&mut self, state: &mut Stage4PanelState, scene_ii: bool) {
        if scene_ii == self.scene_ii {
            return;
        }
        self.track_scene(state);
        let other = state.scene_other;
        state.scene_other = layer_mask(state);
        set_layer_mask(state, other);
        let focus = SECTIONS.map(|s| self.kb.focus(s));
        self.load_focus(self.focus_other);
        self.focus_other = focus;
        self.scene_seen = Some(other);
        self.scene_ii = scene_ii;
    }

    /// Gives each section the focus a program stores.
    fn load_focus(&mut self, focus: [usize; 3]) {
        for (section, layer) in SECTIONS.into_iter().zip(focus) {
            self.kb.select_layer(section, layer);
        }
    }

    /// Copies the Master Clock, the Synth tabs of all three layers, the Organ B, Piano B and
    /// Synth B / C controls, of `prog` (the Effects bay reads `fx_ui.chains`, filled by
    /// `apply_program`). `sync_knobs` follows `apply_program`: when off, the
    /// Synth B / C knobs keep their positions (the tabs and chips always follow).
    pub fn mirror_program(&mut self, prog: &ProgramDecoded, sync_knobs: bool) {
        self.bpm = prog.global.tempo_bpm.clamp(30.0, 300.0);
        SynthTabs::from_decoded(&prog.synth.layer_a).store(self);
        for (i, l) in [&prog.synth.layer_b, &prog.synth.layer_c]
            .into_iter()
            .enumerate()
        {
            let old = self.synth_view[i];
            let mut v = SynthView::from_decoded(l);
            if !sync_knobs {
                // The knobs stay put; the mode and filter model follow, as for layer A.
                v = SynthView {
                    osc_mode: v.osc_mode,
                    waveform: v.waveform,
                    octave: v.octave,
                    filter_model: v.filter_model,
                    tabs: v.tabs,
                    ..old
                };
            }
            self.synth_view[i] = v;
        }
        self.organ_view_b = OrganView::from_decoded_b(&prog.organ);
        self.piano_view_b = PianoView::from_decoded(&prog.piano.layer_b);
    }
}

/// ON flags of the seven layers as a bit mask in `LayerId` order.
pub(super) fn layer_mask(s: &Stage4PanelState) -> u8 {
    [
        s.organ_a_active,
        s.organ_b_active,
        s.piano_a_active,
        s.piano_b_active,
        s.synth_a_active,
        s.synth_b_active,
        s.synth_c_active,
    ]
    .iter()
    .rev()
    .fold(0, |m, on| (m << 1) | u8::from(*on))
}

fn set_layer_mask(s: &mut Stage4PanelState, mask: u8) {
    for (i, on) in [
        &mut s.organ_a_active,
        &mut s.organ_b_active,
        &mut s.piano_a_active,
        &mut s.piano_b_active,
        &mut s.synth_a_active,
        &mut s.synth_b_active,
        &mut s.synth_c_active,
    ]
    .into_iter()
    .enumerate()
    {
        *on = mask & (1 << i) != 0;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn under_the_switch_the_hold_chip_follows_the_program() {
        let mut prog = nord_core::cbin::ProgramDecoded::default();
        prog.global.performance.kb_hold = true;
        let mut state = Stage4PanelState {
            program_performance: false,
            ..Stage4PanelState::default()
        };
        let mut modern = ModernUiState::new(true);
        state.apply_program(&prog);
        modern.sync_program(&mut state);
        assert!(modern.synth_kb_hold);
        state.program_kb_hold = false;
        modern.synth_kb_hold = false;
        state.apply_program(&prog);
        modern.sync_program(&mut state);
        assert!(!modern.synth_kb_hold);
        state.program_performance = true;
        state.apply_program(&prog);
        modern.sync_program(&mut state);
        assert!(modern.synth_kb_hold);
    }

    #[test]
    fn a_synth_preset_reaches_the_step_grid_and_undo_takes_it_back() {
        use nord_core::cbin::SynthPresetDecoded;
        let mut modern = ModernUiState::new(true);
        let mut state = Stage4PanelState::default();
        modern.arp_pattern.turn_preset(5);
        modern.synth_view[0].tabs.arp_pattern.turn_preset(7);
        let before = modern.arp_pattern;

        let mut d = SynthPresetDecoded::default();
        d.layer_a.pattern.steps = 4;
        d.layer_a.pattern.gate = 0b11_00_10_01;
        state.apply_section_preset(&SectionPreset::Synth(Box::new(d)), None);
        state.seal_preset_undo(5);
        modern.sync_program(&mut state);
        assert_eq!(modern.arp_pattern.dial_value(), 0);
        assert_eq!(modern.arp_pattern.step_code(1), "Q");
        assert_eq!(
            modern.synth_view[0].tabs.arp_pattern.dial_value(),
            7,
            "a layer without a stored pattern keeps its own"
        );

        modern.undo_preset_views(&mut state, 5);
        assert_eq!(modern.arp_pattern, before);
    }

    #[test]
    fn piano_and_whole_synth_presets_reach_the_right_layers() {
        use nord_core::cbin::{PianoPresetDecoded, SynthPresetDecoded};
        use nord_core::piano::PianoCategory;
        use nord_core::synth::SynthOscMode;

        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut p = PianoPresetDecoded::default();
        p.layer_a.category = PianoCategory::Clav;
        p.layer_b.category = PianoCategory::Upright;
        let piano = SectionPreset::Piano(Box::new(p));
        state.apply_section_preset(&piano, None);
        modern.sync_program(&mut state);
        assert_eq!(modern.piano_view_b.category, PianoCategory::Upright);
        state.apply_section_preset(&piano, Some(LayerId::PianoB));
        modern.sync_program(&mut state);
        assert_eq!(modern.piano_view_b.category, PianoCategory::Clav);

        let mut d = SynthPresetDecoded::default();
        d.layer_b.osc_mode = SynthOscMode::Fm;
        d.layer_c.osc_mode = SynthOscMode::Sample;
        state.apply_section_preset(&SectionPreset::Synth(Box::new(d)), None);
        modern.sync_program(&mut state);
        assert_eq!(modern.synth_view[0].osc_mode, SynthOscMode::Fm);
        assert_eq!(modern.synth_view[1].osc_mode, SynthOscMode::Sample);
    }

    #[test]
    fn layer_b_and_c_modes_follow_a_program_when_the_knobs_stay() {
        use nord_core::synth::SynthOscMode;

        let mut modern = ModernUiState::new(true);
        let mut prog = ProgramDecoded::default();
        prog.synth.layer_b.osc_mode = SynthOscMode::Sample;
        let cutoff = modern.synth_view[0].cutoff;
        prog.synth.layer_b.filter_cutoff_hz = 500.0;
        modern.mirror_program(&prog, false);
        assert_eq!(modern.synth_view[0].osc_mode, SynthOscMode::Sample);
        assert_eq!(modern.synth_view[0].cutoff, cutoff, "the knob stays");
    }

    #[test]
    fn a_section_preset_refreshes_the_b_and_c_views() {
        use nord_core::cbin::{OrganPresetDecoded, SynthPresetDecoded};
        use nord_core::organ::OrganModel;
        use nord_core::synth::SynthOscMode;

        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut o = OrganPresetDecoded::default();
        o.model_b = OrganModel::Vox;
        state.apply_section_preset(&SectionPreset::Organ(Box::new(o)), None);
        modern.sync_program(&mut state);
        assert_eq!(modern.organ_view_b.model, OrganModel::Vox);

        let mut d = SynthPresetDecoded::default();
        d.layer_a.osc_mode = SynthOscMode::Sample;
        let preset = SectionPreset::Synth(Box::new(d));
        state.apply_section_preset(&preset, Some(LayerId::SynthC));
        modern.sync_program(&mut state);
        assert_eq!(modern.synth_view[1].osc_mode, SynthOscMode::Sample);
        assert_eq!(
            modern.synth_view[0].osc_mode,
            SynthOscMode::Analog,
            "B untouched"
        );
    }

    use super::*;
    use nord_core::synth_types::{LfoDestination, LfoShape};

    #[test]
    fn a_load_takes_the_stored_focus_of_each_scene() {
        let focus = |m: &ModernUiState| SECTIONS.map(|s| m.kb.focus(s));
        let mut prog = program();
        prog.organ.layer_a_enabled = true;
        prog.organ.layer_b_enabled = true;
        prog.synth.layer_b.enabled = true;
        prog.synth.layer_c.enabled = true;
        prog.organ.enable_ii_mask = 0b11;
        prog.synth.enable_ii_mask = 0b111;
        prog.global.layer_focus.0 = [[0, 1, 2], [1, 0, 1]];
        let mut s = Stage4PanelState::default();
        let mut m = ModernUiState::new(false);
        s.apply_program(&prog);
        m.sync_program(&mut s);
        // Organ A although B is on; Piano B is off, so its stored focus moves to A.
        assert_eq!(focus(&m), [0, 0, 2]);
        assert_eq!(s.organ_ui.focus_layer, 0);
        m.kb.select_layer(Section::Organ, 1);
        m.show_scene(&mut s, true);
        assert_eq!(focus(&m), [1, 0, 1]);
        m.show_scene(&mut s, false);
        assert_eq!(focus(&m), [1, 0, 2], "scene I keeps the user's pick");
    }

    fn program() -> ProgramDecoded {
        let mut p = ProgramDecoded::default();
        p.global.tempo_bpm = 93.0;
        let l = &mut p.synth.layer_a;
        l.lfo_shape = LfoShape::SampleAndHold;
        l.lfo_dest = LfoDestination::OscPitch;
        l.lfo_rate_hz = 10.05;
        l.lfo_amount = 0.6;
        l.lfo_mst_clk = true;
        l.osc_env_amount = -0.4;
        l.osc_env_attack_ms = 250.0;
        l.osc_env_decay_ms = 2500.0;
        l.osc_env_to_pitch = true;
        l.arp_enabled = true;
        l.arp.kb_sync = true;
        l.arp.mst_clk = false;
        l.arp.range = 127;
        l.vibrato_mode = 4;
        l.voice_priority = 2;
        let fx = &mut p.synth.fx_a;
        fx.delay_mode = 0b11;
        fx.comp_fast = true;
        fx.reverb_color = 2;
        fx.amp_type_new = 1 << 8;
        p
    }

    #[test]
    fn a_program_load_refreshes_the_tabs_and_chips() {
        let mut m = ModernUiState::new(false);
        m.mirror_program(&program(), true);
        assert_eq!(m.bpm, 93.0);
        assert_eq!((m.lfo_shape_idx, m.lfo_dest_idx), (3, 1));
        assert!((m.lfo_rate - 0.5).abs() < 1e-3, "{}", m.lfo_rate);
        assert!((m.lfo_amt - 0.6).abs() < 1e-6);
        assert!(m.lfo_sync && m.mod_to_pitch && m.arp_run && m.arp_kb_sync && !m.arp_mst_clk);
        assert!((m.osc_env_amt + 0.4).abs() < 1e-6);
        assert!((m.mod_atk - 0.25).abs() < 1e-6);
        assert_eq!(m.mod_dec, 2.5, "the stored time, past 1 s");
        assert_eq!(m.arp_range_oct, 4);
        assert_eq!((m.synth_vibrato_idx, m.synth_priority_idx), (2, 2));
    }

    #[test]
    fn layers_b_and_c_and_the_other_sections_follow_a_load() {
        let mut p = program();
        p.synth.layer_b.lfo_amount = 0.7;
        p.synth.layer_b.filter_cutoff_hz = 1234.0;
        p.synth.layer_c.arp_enabled = true;
        p.organ.model_b = nord_core::organ::OrganModel::Vox;
        p.piano.layer_b.category = nord_core::piano::PianoCategory::Clav;
        let mut m = ModernUiState::new(false);
        m.synth_view[0].detune = 0.9;
        m.mirror_program(&p, true);
        assert!((m.synth_view[0].tabs.lfo_amt - 0.7).abs() < 1e-6);
        assert_eq!(m.synth_view[0].cutoff, 1234.0);
        assert_eq!(m.synth_view[0].detune, 0.0, "the stored OSC CTRL word");
        assert!(m.synth_view[1].tabs.arp_run);
        assert!(
            !m.synth_view[0].tabs.arp_run,
            "layer B has its own run flag"
        );
        assert!(m.arp_run, "layer A's flat fields");
        assert_eq!(m.organ_view_b.model, nord_core::organ::OrganModel::Vox);
        assert_eq!(
            m.piano_view_b.category,
            nord_core::piano::PianoCategory::Clav
        );
    }

    #[test]
    fn knobs_of_layers_b_and_c_stay_when_knob_sync_is_off() {
        let mut p = program();
        p.synth.layer_b.filter_cutoff_hz = 1234.0;
        p.synth.layer_b.lfo_amount = 0.7;
        let mut m = ModernUiState::new(false);
        let before = m.synth_view[0].cutoff;
        m.mirror_program(&p, false);
        assert_eq!(m.synth_view[0].cutoff, before);
        assert!((m.synth_view[0].tabs.lfo_amt - 0.7).abs() < 1e-6);
    }

    #[test]
    fn a_load_points_the_shared_piano_buttons_at_layer_a() {
        let mut p = program();
        p.piano.layer_a.category = nord_core::piano::PianoCategory::Upright;
        p.piano.layer_b.category = nord_core::piano::PianoCategory::Clav;
        let mut s = Stage4PanelState::default();
        s.apply_program(&p);
        s.piano_cat = nord_core::piano::PianoCategory::Clav; // as if B had the focus at load
        let mut m = ModernUiState::new(false);
        m.sync_program(&mut s);
        assert_eq!(s.piano_cat, nord_core::piano::PianoCategory::Upright);
    }

    #[test]
    fn sync_program_runs_once_per_load() {
        let mut s = Stage4PanelState::default();
        let mut m = ModernUiState::new(false);
        m.sync_program(&mut s);
        assert_eq!(m.bpm, 120.0, "no program loaded yet");
        s.apply_program(&program());
        m.sync_program(&mut s);
        assert_eq!(m.bpm, 93.0);
        m.bpm = 140.0;
        m.sync_program(&mut s);
        assert_eq!(m.bpm, 140.0, "same load is not mirrored twice");
        s.apply_program(&program());
        m.sync_program(&mut s);
        assert_eq!(m.bpm, 93.0, "a new load is");
    }

    #[test]
    fn a_sample_preset_turns_the_filter_chip_of_its_layer_off() {
        let mut m = ModernUiState::new(false);
        let mut state = Stage4PanelState {
            synth_sample_bypass: [true, false, true],
            ..Default::default()
        };
        m.sync_program(&mut state);
        assert!(!m.synth_filter.on);
        assert!(m.synth_view[0].tabs.filter.on);
        assert!(!m.synth_view[1].tabs.filter.on);
        assert_eq!(state.synth_sample_bypass, [false; 3]);
    }
}
