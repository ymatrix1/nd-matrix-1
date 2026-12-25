//! Interactive front-panel state shared between the Modern UI, `.ns4b` library, and DAW plugin.

use super::ui_state::ProgramUi;
use crate::audio::AudioCommand;
use crate::panel::ui_state::fx::ChainUi;
use nord_core::organ::{OrganModel, RotarySpeed, ScannerMode};
use nord_core::piano::{PianoCategory, PianoTimbre, VelocityTouch};
use nord_core::synth::{FilterModel, SynthOscMode, VaWaveform};

/// Complete Nord Stage 4 interactive front-panel GUI state.
pub struct Stage4PanelState {
    // Per-area UI-only state (see `ui_state/`), one file per area.
    pub organ_ui: super::ui_state::OrganUi,
    pub piano_ui: super::ui_state::PianoUi,
    pub synth_ui: super::ui_state::SynthUi,
    pub fx_ui: super::ui_state::FxUi,
    pub program_ui: super::ui_state::ProgramUi,
    /// Zoom and pan of the classic panel (`baked_zoom.rs`).
    pub baked_zoom: super::baked_zoom::BakedZoom,

    // Master & Controllers (Bay 1)
    pub master_volume: f32,
    pub pitch_stick: f32,
    pub mod_wheel: f32,
    pub rotary_speed: RotarySpeed,
    pub rotary_drive: f32,
    pub rotary_stop: bool,

    // Organ Section (Bay 2)
    pub organ_a_active: bool,
    pub organ_b_active: bool,
    pub organ_a_level: f32,
    pub organ_b_level: f32,
    pub organ_model: OrganModel,
    pub organ_drawbars: [u8; 9],
    pub scanner_mode: ScannerMode,
    pub scanner_on: bool,
    pub perc_on: bool,
    pub perc_soft: bool,
    pub perc_fast: bool,
    pub perc_third: bool,
    pub organ_octave: i8,

    // Piano Section (Bay 3)
    pub piano_a_active: bool,
    pub piano_b_active: bool,
    pub piano_a_level: f32,
    pub piano_b_level: f32,
    pub piano_cat: PianoCategory,
    pub piano_timbre: PianoTimbre,
    pub piano_touch: VelocityTouch,
    pub string_res: bool,
    pub pedal_noise: bool,
    pub piano_octave: i8,
    pub loaded_piano_name: Option<String>,
    /// Sound of Piano B (`loaded_piano_name` is Piano A).
    pub loaded_piano_b_name: Option<String>,

    // Program / Morph Section (Bay 4)
    pub prog_id: String,
    pub prog_title: String,
    pub morph_wheel_active: bool,
    pub morph_at_active: bool,
    pub morph_ctrl_active: bool,
    pub split_active: bool,
    pub active_program_idx: u8,

    // Synth Section (Bay 5)
    pub synth_a_active: bool,
    pub synth_b_active: bool,
    pub synth_c_active: bool,
    pub synth_a_level: f32,
    pub synth_b_level: f32,
    pub synth_c_level: f32,
    pub synth_osc_mode: SynthOscMode,
    pub synth_waveform: VaWaveform,
    pub synth_detune: f32,
    pub synth_filter_model: FilterModel,
    pub synth_cutoff: f32,
    pub synth_resonance: f32,
    pub synth_drive: f32,
    pub synth_attack: f32,
    pub synth_decay: f32,
    pub synth_release: f32,
    pub synth_octave: i8,
    /// Transpose stored in the loaded program (0 when it has none), added to the global one.
    pub program_transpose: i8,
    pub loaded_sample_name: Option<String>,
    /// Samples of Synth B and C (`loaded_sample_name` is Synth A).
    pub loaded_sample_bc_names: [Option<String>; 2],
    /// The sample name the last Synth Layer Init dropped: layer, name, `edit_count` after it.
    pub init_dropped_name: Option<(usize, String, u32)>,
    /// The sound names before the last preset load, for an Undo of it.
    pub preset_undo: Option<super::sound_names::PresetUndo>,
    /// When a preset load was last undone: its sounds still decoding are dropped.
    pub preset_undone_at: u64,

    // Layer Effects Section (Bay 6)
    pub fx_focus: usize,

    // Keybed & Panel Recall Options
    pub sync_knobs_on_program_load: bool,
    /// Layer ON mask of the Layer Scene that is not shown (bit = `LayerId`).
    pub scene_other: u8,
    pub mouse_held_note: Option<u8>,
    pub midi_active_keys: [bool; 128],
    /// Computer-keyboard playing (A S D F ... keys), see `computer_kb.rs`.
    pub computer_kb: super::computer_kb::ComputerKeyboard,

    /// Engine telemetry of this frame and the MIDI / EXTERN blink timers (see `telemetry.rs`).
    pub telemetry: crate::telemetry::PanelTelemetry,
    pub leds: crate::telemetry::PanelLeds,
    /// Counts `apply_program` calls; the Modern UI refreshes the values it keeps itself when it
    /// differs from the number it last saw (`modern_ui/program_mirror.rs`).
    pub program_seq: u32,
    /// `--program-fx-global`: a loaded program shows its stored GLOBAL modes, as the engine
    /// applies them.
    pub program_fx_global: bool,
    /// `--program-performance`: a loaded program shows its KB Hold and pitch stick switches, as
    /// the engine applies them.
    pub program_performance: bool,
    /// Synth B and C got a user-picked sample that the Modern UI view has not adopted yet.
    pub synth_sample_picks: [bool; 2],
    /// The Preset Library load (preset, single layer) the Modern UI has not mirrored yet.
    pub pending_preset: Option<(
        nord_core::cbin::SectionPreset,
        Option<nord_core::morph::LayerId>,
    )>,
    /// The program of the last `apply_program`, for the Modern UI mirror.
    pub loaded_program: Option<Box<nord_core::cbin::ProgramDecoded>>,
}

impl Default for Stage4PanelState {
    fn default() -> Self {
        Self {
            organ_ui: Default::default(),
            piano_ui: Default::default(),
            synth_ui: Default::default(),
            fx_ui: Default::default(),
            program_ui: Default::default(),
            baked_zoom: Default::default(),
            master_volume: 0.85,
            program_fx_global: false,
            program_performance: false,
            pitch_stick: 0.0,
            mod_wheel: 0.0,
            rotary_speed: RotarySpeed::Slow,
            rotary_drive: 0.25,
            rotary_stop: false,

            organ_a_active: true,
            organ_b_active: false,
            organ_a_level: 0.85,
            organ_b_level: 0.0,
            organ_model: OrganModel::B3,
            organ_drawbars: [8, 8, 8, 0, 0, 0, 0, 0, 0],
            scanner_mode: ScannerMode::C3,
            scanner_on: false,
            perc_on: true,
            perc_soft: false,
            perc_fast: true,
            perc_third: false,
            organ_octave: 0,

            piano_a_active: true,
            piano_b_active: false,
            piano_a_level: 0.90,
            piano_b_level: 0.0,
            piano_cat: PianoCategory::Grand,
            piano_timbre: PianoTimbre::Off,
            piano_touch: VelocityTouch::Medium,
            string_res: true,
            pedal_noise: true,
            piano_octave: 0,
            loaded_piano_name: None,
            loaded_piano_b_name: None,

            prog_id: "A:11".to_string(),
            prog_title: crate::branding::DEFAULT_PROGRAM_TITLE.to_string(),
            morph_wheel_active: false,
            morph_at_active: false,
            morph_ctrl_active: false,
            split_active: false,
            active_program_idx: 1,

            synth_a_active: false,
            synth_b_active: false,
            synth_c_active: false,
            synth_a_level: 0.70,
            synth_b_level: 0.0,
            synth_c_level: 0.0,
            synth_osc_mode: SynthOscMode::Analog,
            synth_waveform: VaWaveform::Saw,
            synth_detune: 0.3,
            synth_filter_model: FilterModel::Ladder24,
            synth_cutoff: 2400.0,
            synth_resonance: 0.3,
            synth_drive: 0.2,
            synth_attack: 0.005,
            synth_decay: 0.3,
            synth_release: 0.25,
            synth_octave: 0,
            program_transpose: 0,
            loaded_sample_name: None,
            loaded_sample_bc_names: [None, None],
            init_dropped_name: None,
            preset_undo: None,
            preset_undone_at: 0,

            fx_focus: 0,
            sync_knobs_on_program_load: false,
            // `LayerSceneState::default` of the engine: every layer in Scene II.
            scene_other: 0x7F,
            mouse_held_note: None,
            midi_active_keys: [false; 128],
            computer_kb: Default::default(),
            telemetry: Default::default(),
            leds: Default::default(),
            program_seq: 0,
            synth_sample_picks: [false; 2],
            pending_preset: None,
            loaded_program: None,
        }
    }
}

impl Stage4PanelState {
    /// Runs an action of the Program bay and returns its commands. The location and name of the
    /// panel follow only a program that the action chose or stored, so a preset loaded elsewhere
    /// (`U:01`) keeps its own.
    pub(super) fn edit_program(
        &mut self,
        action: impl FnOnce(&mut ProgramUi) -> Vec<AudioCommand>,
    ) -> Vec<AudioCommand> {
        let shown = |p: &ProgramUi| (p.recall_seq, p.loc, p.title.clone());
        let before = shown(&self.program_ui);
        let commands = action(&mut self.program_ui);
        if shown(&self.program_ui) != before {
            let mut button = 0;
            self.program_ui
                .write_back(&mut self.prog_id, &mut self.prog_title, &mut button);
        }
        commands
    }

    /// Start of a frame of the stage panel: runs the timers of the Program bay (a program chosen
    /// in LIST loads after a delay, messages go away) and takes in a program that another part of
    /// the app loaded.
    pub(crate) fn begin_program_frame(&mut self, now_ms: u32) {
        // Lit keys and the MIDI LED come from the telemetry (`leds`).
        const NO_KEYS: [bool; 128] = [false; 128];
        self.program_ui
            .begin_frame(now_ms, &NO_KEYS, &self.prog_id, &self.prog_title);
        if self.program_ui.title != self.prog_title && !self.program_ui.live.is_active() {
            self.program_ui.title.clone_from(&self.prog_title);
        }
    }

    /// Synchronizes the front-panel controls with a loaded Clavia `ProgramDecoded`.
    /// The panel's KB Hold and PSTICK controls from the program's stored switches, matching
    /// `Stage4Engine::set_program_performance`. The Piano has one PSTICK button for both layers.
    fn mirror_performance(&mut self, f: &nord_core::cbin::program_perf::PerformanceFlags) {
        let ranges = nord_core::engine::PSTICK_RANGE_LIST;
        self.organ_ui.pstick = [f.organ_pstick; 2];
        self.piano_ui.pstick = f.piano_pstick[0] || f.piano_pstick[1];
        self.synth_ui.pstick = f.synth_pstick;
        self.synth_ui.pstick_range = f
            .synth_range_index
            .map(|i| ranges[usize::from(i).min(ranges.len() - 1)]);
        self.synth_ui.kb_hold = f.kb_hold;
        for (layer, follows) in self.synth_ui.layers.iter_mut().zip(f.synth_hold_layer) {
            layer.kb_hold_exclude = !follows;
        }
    }

    pub fn apply_program(&mut self, prog: &nord_core::cbin::ProgramDecoded) {
        self.program_seq = self.program_seq.wrapping_add(1);
        self.synth_sample_picks = [false; 2]; // the program's oscillator modes win
        self.loaded_program = Some(Box::new(prog.clone()));
        self.pending_preset = None;
        if !prog.name.is_empty() {
            self.prog_title = prog.name.clone();
        }
        let bank_ch = (b'A' + (prog.bank_index as u8).min(7)) as char;
        let slot_idx = prog.location_index & 63;
        let page = (slot_idx / 8) + 1;
        let btn = (slot_idx % 8) + 1;
        self.prog_id = format!("{bank_ch}:{page}{btn}");
        self.active_program_idx = btn as u8;

        let cat_mask = match prog.category_id {
            0x07 | 0x12 => 1 << 0,                             // Organ A
            0x09 | 0x16 | 0x17 | 0x18 | 0x19 => 1 << 2,        // Piano A
            0x1E => (1 << 2) | (1 << 4),                       // Piano A + Synth A
            0x2A..=0x2F | 0x06 | 0x0B | 0x0D | 0x34 => 1 << 4, // Synth A
            _ => (1 << 0) | (1 << 2) | (1 << 4),
        };
        // The mask the engine plays under `FirmwareRouting` (the Firmware bar default): the stored
        // scene mask plus layer A in every enabled section without a layer (OQ25). The category
        // guess is only the fallback for a program with no enabled section (synthetic programs).
        let firmware_mask = nord_core::engine::default_layer_a(
            prog.global.section_enable_i,
            prog.global.scene_1_mask,
        );
        let scene_mask = if firmware_mask != 0 {
            firmware_mask
        } else if prog.global.scene_1_mask != 0 {
            prog.global.scene_1_mask
        } else {
            cat_mask
        };

        let scene_ii_mask = nord_core::engine::default_layer_a(
            prog.global.section_enable_ii,
            prog.global.scene_2_mask,
        );
        self.scene_other = [scene_ii_mask, prog.global.scene_2_mask, scene_mask]
            .into_iter()
            .find(|m| *m != 0)
            .unwrap_or(scene_mask);

        let range = nord_core::engine::TRANSPOSE_RANGE;
        self.program_transpose = if prog.global.transpose_enabled {
            prog.global.transpose.clamp(-range, range)
        } else {
            0
        };

        // Organ section
        self.organ_a_active = (scene_mask & (1 << 0)) != 0;
        self.organ_b_active = (scene_mask & (1 << 1)) != 0;
        self.organ_a_level = prog.organ.layer_a_level;
        self.organ_b_level = prog.organ.layer_b_level;
        self.mirror_organ(&prog.organ);
        let split = prog.global.split_enabled;
        // The Split screen and the Modern UI chip start from the program's own points, so SPLIT ON
        // changes only the on state.
        self.program_ui.split.seed(&prog.global);
        self.split_active = split;
        self.mirror_organ_zones(
            &prog.global.kb_zone,
            prog.global.split_zone_enabled.map(|z| z && split),
        );

        // Piano section
        self.piano_a_active = (scene_mask & (1 << 2)) != 0;
        self.piano_b_active = (scene_mask & (1 << 3)) != 0;
        self.mirror_piano(&prog.piano);

        // Synth section
        self.synth_a_active = (scene_mask & (1 << 4)) != 0;
        self.synth_b_active = (scene_mask & (1 << 5)) != 0;
        self.synth_c_active = (scene_mask & (1 << 6)) != 0;
        self.synth_a_level = prog.synth.layer_a.level;
        self.synth_b_level = prog.synth.layer_b.level;
        self.synth_c_level = prog.synth.layer_c.level;
        // The per-layer SAMPLE OPT follows the stored `kSmpDynamic` word, so the display and the
        // next dial step start from what the engine plays (a layer without a stored word: Natural).
        for (ui, layer) in self.synth_ui.layers.iter_mut().zip([
            &prog.synth.layer_a,
            &prog.synth.layer_b,
            &prog.synth.layer_c,
        ]) {
            ui.sample_dyn = layer.raw.map_or(0, |r| r.smp_dynamic.min(3));
        }
        self.synth_osc_mode = prog.synth.layer_a.osc_mode;
        self.synth_waveform = prog.synth.layer_a.waveform;
        self.synth_filter_model = prog.synth.layer_a.filter_model;
        self.synth_octave = prog.synth.layer_a.octave.clamp(-2, 2);

        if self.program_performance {
            self.mirror_performance(&prog.global.performance);
        }

        // The focus below moves off a GROUP / GLOBAL tab; the engine ends the modes on load too.
        self.fx_ui.clear_sharing();

        // Global / FX focus on first active primary section
        self.fx_focus = if self.synth_a_active {
            2
        } else if self.piano_a_active {
            1
        } else {
            0
        };
        if self.program_fx_global {
            // the engine's source layer may differ; the flagged blocks are identical
            let slot = [0, 1, 3][self.fx_focus.min(2)];
            let flags = prog.global.global_fx;
            self.fx_ui.global_delay = flags.delay.then_some(slot);
            self.fx_ui.global_comp = flags.compressor.then_some(slot);
            self.fx_ui.global_reverb = flags.reverb.then_some(slot);
        }
        self.fx_ui.amp_before_off = Default::default();
        for (chain, fx) in self.fx_ui.chains.iter_mut().zip([
            &prog.organ.fx,
            &prog.piano.fx_a,
            &prog.piano.fx_b,
            &prog.synth.fx_a,
            &prog.synth.fx_b,
            &prog.synth.fx_c,
        ]) {
            let rack_on = chain.rack_on;
            *chain = ChainUi::from_decoded(fx);
            chain.rack_on = rack_on;
        }

        // Physical potentiometer knobs remain fixed if sync_knobs_on_program_load is false (matching NS4 hardware).
        if self.sync_knobs_on_program_load {
            self.synth_detune = (prog.synth.layer_a.detune / 10.0).clamp(0.0, 1.0);
            self.synth_cutoff = prog.synth.layer_a.filter_cutoff_hz.clamp(40.0, 15000.0);
            self.synth_resonance = prog.synth.layer_a.filter_resonance.clamp(0.0, 1.0);
            self.synth_drive = prog.synth.layer_a.filter_drive.clamp(0.0, 1.0);
            self.synth_attack = (prog.synth.layer_a.env_attack_ms / 1000.0).clamp(0.001, 2.0);
            self.synth_decay = (prog.synth.layer_a.env_decay_ms / 1000.0).clamp(0.01, 4.0);
            self.synth_release = (prog.synth.layer_a.env_release_ms / 1000.0).clamp(0.01, 4.0);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn under_the_switch_the_panel_shows_the_program_performance_state() {
        let mut prog = nord_core::cbin::ProgramDecoded::default();
        let f = &mut prog.global.performance;
        f.kb_hold = true;
        f.synth_hold_layer = [true, false, true];
        f.synth_pstick = [false, true, true];
        f.synth_range_index = [8, 1, 7];
        f.piano_pstick = [false, true];
        f.organ_pstick = true;
        let mut s = Stage4PanelState::default();
        s.apply_program(&prog);
        assert!(!s.synth_ui.kb_hold && !s.organ_ui.pstick[0]);
        s.program_performance = true;
        s.apply_program(&prog);
        assert!(s.synth_ui.kb_hold && s.piano_ui.pstick);
        assert_eq!(s.organ_ui.pstick, [true; 2]);
        assert_eq!(s.synth_ui.pstick, [false, true, true]);
        assert_eq!(s.synth_ui.pstick_range, [-12, 2, 12]);
        assert!(s.synth_ui.layers[1].kb_hold_exclude);
        assert!(!s.synth_ui.layers[0].kb_hold_exclude);
    }

    #[test]
    fn under_the_switch_the_panel_shows_the_program_global_modes() {
        let mut prog = nord_core::cbin::ProgramDecoded::default();
        prog.global.global_fx.reverb = true;
        let mut s = Stage4PanelState::default();
        s.apply_program(&prog);
        assert!(s.fx_ui.sharing().reverb_global.is_none());
        s.program_fx_global = true;
        s.apply_program(&prog);
        assert!(s.fx_ui.sharing().reverb_global.is_some());
        assert!(s.fx_ui.sharing().delay_global.is_none());
    }

    #[test]
    fn loading_a_program_ends_group_and_global_with_the_focus_change() {
        let mut s = Stage4PanelState::default();
        crate::modern_ui::fx_modes::select_tab(&mut s, crate::modern_ui::fx_modes::TAB_GRP_S);
        assert!(s.fx_ui.sharing().any());
        s.apply_program(&nord_core::cbin::ProgramDecoded::default());
        assert!(!s.fx_ui.sharing().any(), "modes outlived the tab");
    }

    use super::*;

    #[test]
    fn a_program_load_mirrors_the_stored_sample_dynamics_into_every_layer() {
        use nord_core::cbin::synth_raw::SynthLayerRaw;
        let mut prog = nord_core::cbin::ProgramDecoded::default();
        let raw = |v| {
            Some(SynthLayerRaw {
                smp_dynamic: v,
                ..Default::default()
            })
        };
        prog.synth.layer_a.raw = raw(1);
        prog.synth.layer_b.raw = raw(3);
        prog.synth.layer_c.raw = None;
        let mut s = Stage4PanelState::default();
        s.synth_ui.layers[2].sample_dyn = 2;
        s.apply_program(&prog);
        let dyns: Vec<u8> = s.synth_ui.layers.iter().map(|l| l.sample_dyn).collect();
        assert_eq!(dyns, [1, 3, 0], "layer C has no stored word: Natural");
    }

    #[test]
    fn loading_a_program_seeds_the_split_screen_from_it() {
        let mut prog = nord_core::cbin::ProgramDecoded::default();
        prog.global.split_enabled = true;
        prog.global.split_zone_enabled = [true, false, false];
        prog.global.split_points = [41, 65, 89];
        let mut s = Stage4PanelState::default();
        s.apply_program(&prog);
        assert!(s.split_active && s.program_ui.split.on);
        assert_eq!(s.program_ui.split.notes, [41, 65, 89]);
        assert_eq!(s.program_ui.split.enabled, [true, false, false]);
    }

    #[test]
    fn default_state_values() {
        let s = Stage4PanelState::default();
        assert_eq!(s.prog_id, "A:11");
        assert_eq!(s.organ_drawbars[0], 8);
        assert!(s.mouse_held_note.is_none());
    }

    /// A program picked in LIST loads after a delay, which only a running frame can end.
    #[test]
    fn a_program_picked_in_the_list_loads_when_its_time_has_come() {
        let mut s = Stage4PanelState::default();
        s.program_ui.catalog.programs = vec!["Program/Bank A/First.ns4p".into()];
        s.program_ui.list_load_due = Some((500, 0));
        s.begin_program_frame(400);
        assert!(s.program_ui.requests.is_empty() && s.program_ui.needs_repaint());
        s.begin_program_frame(500);
        assert_eq!(s.program_ui.requests.len(), 1);
        s.prog_title = "Loaded elsewhere".into();
        s.begin_program_frame(501);
        assert_eq!(s.program_ui.title, "Loaded elsewhere");
    }
}
