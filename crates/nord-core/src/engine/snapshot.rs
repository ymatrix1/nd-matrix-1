//! `ProgramState`: the panel state of a whole program, used by Undo, Copy/Paste of a program
//! and the Live Mode slots (manual p.43-44).
//!
//! Capturing clones the layers, so it allocates: call it from the control thread only. The
//! captured layers have all notes released, so restoring a state never revives a sounding note.
//! FX chains are stored as [`FxParams`] (no delay or reverb buffers), which keeps a state small.

use super::*;

/// Panel state of one program. Not part of it: Master bus, MIDI channels, sample rate and
/// the notes currently held.
#[derive(Debug, Clone)]
pub struct ProgramState {
    pub(super) organ_a: Box<OrganLayer>,
    pub(super) organ_b: Box<OrganLayer>,
    pub(super) piano_a: Box<PianoLayer>,
    pub(super) piano_b: Box<PianoLayer>,
    pub(super) synth_a: Box<SynthLayer>,
    pub(super) synth_b: Box<SynthLayer>,
    pub(super) synth_c: Box<SynthLayer>,
    pub(super) fx: [FxParams; 7],
    pub(super) layer_levels: [MorphParameter; 7],
    pub(super) synth_cutoff_morph: [MorphParameter; 3],
    pub(super) synth_morph: [crate::synth_morph::SynthMorphSet; 3],
    pub(super) scene: LayerSceneState,
    pub(super) split_router: KeybedSplitRouter,
    /// Firmware zone routing of the program: `kKbZone` code per layer and the active split points.
    pub(super) kb_zone: [u8; 7],
    /// Per Program output bus of each source (`OutputRouting::bus`).
    pub(super) program_bus: [u8; 7],
    pub(super) extern_layers: [ExternLayer; 3],
    pub(super) extern_velocity: [AuxVelocityCurve; 3],
    pub(super) extern_devices: [ExternDevices; 3],
    pub(super) aux_kb: AuxKb,
    /// Synth SUSTPED of layers A, B, C.
    pub(super) sustain: [bool; 3],
    pub(super) organ_sustain: [bool; 2],
    pub(super) panel_baseline: super::panel_store::PanelBaseline,
    pub(super) split_active: [bool; 3],
    pub(super) transpose: i8,
    pub(super) stored_transpose: i8,
    pub(super) program_level_db: f32,
    pub(super) tempo_bpm: f32,
    pub(super) clock_kbd_sync: u8,
    pub(super) compressor_amount: f32,
    pub(super) fx_sharing: FxSharing,
    /// PSTICK switches and Synth bend ranges. Restored only under `program_performance`, where
    /// they belong to the program; otherwise they stay panel settings.
    pub(super) pstick: [bool; 7],
    pub(super) pstick_range: [i8; 7],
    /// The rotary was loaded from the bits the firmware reads (`--leslie-program-fields`), so the
    /// export compares against that reading.
    pub(super) rotary_from_firmware: bool,
}

impl ProgramState {
    /// Synth layer `0..3` (A, B, C) is set to play a sample. The export keeps the stored
    /// oscillator mode, so a STORE after picking a sample writes it from this.
    pub fn synth_plays_sample(&self, layer: usize) -> bool {
        let layers = [&self.synth_a, &self.synth_b, &self.synth_c];
        layers
            .get(layer)
            .is_some_and(|s| s.osc_mode == crate::synth::SynthOscMode::Sample)
    }

    /// Active organ models of this stored state (falls back to layer A when neither layer is
    /// active).
    pub fn organ_models(
        &self,
    ) -> (
        Option<crate::organ::OrganModel>,
        Option<crate::organ::OrganModel>,
    ) {
        let a = self
            .scene
            .is_layer_active(LayerId::OrganA)
            .then_some(self.organ_a.model);
        let b = self
            .scene
            .is_layer_active(LayerId::OrganB)
            .then_some(self.organ_b.model);
        if a.is_none() && b.is_none() {
            (Some(self.organ_a.model), None)
        } else {
            (a, b)
        }
    }

    /// Active piano categories of this stored state (falls back to layer A when neither layer is
    /// active).
    pub fn piano_categories(
        &self,
    ) -> (
        Option<crate::piano::PianoCategory>,
        Option<crate::piano::PianoCategory>,
    ) {
        let a = self
            .scene
            .is_layer_active(LayerId::PianoA)
            .then_some(self.piano_a.category);
        let b = self
            .scene
            .is_layer_active(LayerId::PianoB)
            .then_some(self.piano_b.category);
        if a.is_none() && b.is_none() {
            (Some(self.piano_a.category), None)
        } else {
            (a, b)
        }
    }
}

/// [`released`] for an organ layer, without the engine's firmware Leslie (D483).
pub(super) fn released_organ(layer: &OrganLayer) -> Box<OrganLayer> {
    let mut copy = released(layer, |l, n| l.note_off(n));
    copy.leslie_fw = None;
    copy
}

/// [`released`] for a synth layer, KB Hold's latched notes included.
pub(super) fn released_synth(layer: &SynthLayer) -> Box<SynthLayer> {
    let mut copy = released(layer, |l, n| l.note_off(n));
    copy.release_latched();
    copy
}

/// [`released`] for a piano layer: the notes ringing without a damper are released too.
pub(super) fn released_piano(layer: &PianoLayer) -> Box<PianoLayer> {
    let mut copy = released(layer, |l, n| l.note_off(n));
    copy.damp_top_keys();
    copy
}

/// Clones `layer` onto the heap with every note released (all 128 note-offs on the copy).
pub(super) fn released<L: Clone>(layer: &L, off: impl Fn(&mut L, u8)) -> Box<L> {
    let mut copy = Box::new(layer.clone());
    for note in 0..128u8 {
        off(&mut copy, note);
    }
    copy
}

impl Stage4Engine {
    /// Captures the panel state of the current program (allocates; control thread only).
    pub fn capture_state(&self) -> Box<ProgramState> {
        Box::new(ProgramState {
            organ_a: released_organ(&self.organ_a),
            organ_b: released_organ(&self.organ_b),
            piano_a: released_piano(&self.piano_a),
            piano_b: released_piano(&self.piano_b),
            synth_a: released_synth(&self.synth_a),
            synth_b: released_synth(&self.synth_b),
            synth_c: released_synth(&self.synth_c),
            fx: std::array::from_fn(|i| FxParams::capture(&self.fx_chains[i])),
            layer_levels: self.layer_levels,
            synth_cutoff_morph: self.synth_cutoff_morph,
            synth_morph: self.synth_morph,
            scene: self.scene,
            split_router: self.split_router,
            kb_zone: self.routing.kb_zone,
            program_bus: self.output_routing.bus,
            extern_layers: self.extern_out.layers,
            extern_velocity: self.extern_menu.velocity,
            extern_devices: self.extern_menu.devices,
            aux_kb: self.aux_kb,
            sustain: std::array::from_fn(|i| self.pedals.sustped[4 + i]),
            organ_sustain: std::array::from_fn(|i| self.pedals.sustped[i]),
            panel_baseline: self.panel_baseline,
            split_active: self.routing.split_active,
            transpose: self.transpose,
            stored_transpose: self.stored_transpose,
            program_level_db: self.program_level_db,
            tempo_bpm: self.master_clock.bpm,
            clock_kbd_sync: self.clock_kbd_sync,
            compressor_amount: self.master_bus.compressor_amount,
            fx_sharing: self.fx_sharing,
            pstick: self.pedals.pstick,
            pstick_range: self.pedals.pstick_range,
            rotary_from_firmware: self.rotary_program.on(),
        })
    }

    /// Exchanges the Extern settings and the Aux KB switch and curve with `s`: moves only, so
    /// `swap_state` may call it in the audio callback. The Extern channel (a MIDI menu setting)
    /// and the Aux channel and layers (programs do not decode them) stay.
    pub(super) fn swap_program_extern(&mut self, s: &mut ProgramState) {
        for i in 0..3 {
            let live = self.extern_out.layers[i];
            let stored = s.extern_layers[i];
            // releases the sounding notes of a layer that changes mode
            if live.enabled != stored.enabled {
                self.set_layer_extern(i, stored.enabled);
            }
            self.extern_out.layers[i] = ExternLayer {
                channel: live.channel,
                ..stored
            };
            s.extern_layers[i] = live;
        }
        std::mem::swap(&mut self.extern_menu.velocity, &mut s.extern_velocity);
        std::mem::swap(&mut self.extern_menu.devices, &mut s.extern_devices);
        std::mem::swap(&mut self.aux_kb.enabled, &mut s.aux_kb.enabled);
        std::mem::swap(&mut self.aux_kb.curve, &mut s.aux_kb.curve);
    }

    /// Exchanges the Synth SUSTPED bits and the STORE baseline, after the pitch stick was
    /// restored. Moves only (`swap_state` calls it in the audio callback).
    pub(super) fn swap_program_switches(
        &mut self,
        sustain: &mut [bool; 3],
        organ_sustain: &mut [bool; 2],
        baseline: &mut super::panel_store::PanelBaseline,
    ) {
        if self.synth_sustain_program {
            for (live, stored) in self.pedals.sustped[4..7].iter_mut().zip(sustain) {
                std::mem::swap(live, stored);
            }
            self.release_unsustained_synth_notes();
        }
        self.swap_organ_sustain(organ_sustain);
        std::mem::swap(&mut self.panel_baseline, baseline);
        // What a run switch keeps from the panel is not a change of the restored program.
        if !self.synth_sustain_program {
            self.panel_baseline.shown.sustain = std::array::from_fn(|i| self.pedals.sustped[4 + i]);
        }
        if !self.organ_sustain_program {
            self.panel_baseline.shown.organ_sustain =
                std::array::from_fn(|i| self.pedals.sustped[i]);
        }
        if !self.program_performance {
            self.panel_baseline.shown.pstick = self.pedals.pstick;
            self.panel_baseline.shown.synth_range =
                std::array::from_fn(|i| self.pedals.pstick_range[4 + i]);
        }
    }

    /// Replaces the panel state with `state` (moves the layers in; no clone). Held notes keep
    /// their hold counts, so later note-offs stay balanced.
    pub fn apply_state(&mut self, state: Box<ProgramState>) {
        let mut s = *state;
        self.swap_program_extern(&mut s);
        // Run options are not program state: the stored layers take over the current ones.
        s.organ_a.exchange_run_switches(&mut self.organ_a);
        s.organ_b.exchange_run_switches(&mut self.organ_b);
        s.piano_a.keep_run_switches(&self.piano_a);
        s.piano_b.keep_run_switches(&self.piano_b);
        s.synth_a.keep_run_switches(&self.synth_a);
        s.synth_b.keep_run_switches(&self.synth_b);
        s.synth_c.keep_run_switches(&self.synth_c);
        s.organ_a.swap_engine_owned(&mut self.organ_a);
        s.organ_b.swap_engine_owned(&mut self.organ_b);
        self.organ_a = s.organ_a;
        self.organ_b = s.organ_b;
        s.piano_a.swap_engine_owned(&mut self.piano_a);
        s.piano_b.swap_engine_owned(&mut self.piano_b);
        self.piano_a = s.piano_a;
        self.piano_b = s.piano_b;
        self.synth_a = s.synth_a;
        self.synth_b = s.synth_b;
        self.synth_c = s.synth_c;
        self.set_global_settings(self.settings);
        for (chain, params) in self.fx_chains.iter_mut().zip(&s.fx) {
            params.apply(chain);
        }
        self.layer_levels = s.layer_levels;
        for i in 0..3 {
            self.extern_rebase_volume(i);
        }
        self.synth_cutoff_morph = s.synth_cutoff_morph;
        self.synth_morph = s.synth_morph;
        for set in &mut self.synth_morph {
            set.forget_fields();
        }
        self.scene = s.scene;
        self.split_router = s.split_router;
        self.routing.kb_zone = s.kb_zone;
        self.output_routing.bus = s.program_bus;
        self.routing.split_active = s.split_active;
        self.set_transpose(s.transpose);
        self.stored_transpose = s.stored_transpose;
        self.set_program_level_db(s.program_level_db);
        self.fx_sharing = s.fx_sharing;
        if self.program_performance {
            self.pedals.pstick = s.pstick;
            self.pedals.pstick_range = s.pstick_range;
            self.apply_bend();
        }
        self.swap_program_switches(&mut s.sustain, &mut s.organ_sustain, &mut s.panel_baseline);
        self.master_clock.bpm = s.tempo_bpm;
        self.clock_kbd_sync = s.clock_kbd_sync;
        self.master_bus.compressor_amount = s.compressor_amount;
        for fx in self.fx_chains.iter_mut() {
            fx.snap_delay_time(self.master_clock.bpm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_then_apply_restores_panel_state() {
        let mut e = Stage4Engine::new(48_000.0);
        e.organ_a.drawbars[0] = 3;
        e.layer_levels[2].base = 0.33;
        e.fx_chains[4].delay_mix = 0.9;
        e.set_transpose(-4);
        e.set_program_level_db(-3.5);
        e.master_clock.bpm = 97.0;
        let state = e.capture_state();
        e.organ_a.drawbars[0] = 8;
        e.layer_levels[2].base = 0.9;
        e.fx_chains[4].delay_mix = 0.1;
        e.set_transpose(2);
        e.set_program_level_db(0.0);
        e.master_clock.bpm = 120.0;
        e.apply_state(state);
        assert_eq!(e.organ_a.drawbars[0], 3);
        assert_eq!(e.layer_levels[2].base, 0.33);
        assert_eq!(e.fx_chains[4].delay_mix, 0.9);
        assert_eq!(e.transpose(), -4);
        assert_eq!(e.program_level_db(), -3.5);
        assert_eq!(e.master_clock.bpm, 97.0);
    }

    #[test]
    fn capture_then_apply_restores_the_zone_routing() {
        let mut e = Stage4Engine::new(48_000.0);
        e.routing.kb_zone = [0, 6, 1, 2, 3, 4, 5];
        e.routing.split_active = [true, false, true];
        let state = e.capture_state();
        e.routing.kb_zone = [5; 7];
        e.routing.split_active = [false; 3];
        e.apply_state(state);
        assert_eq!(e.routing.kb_zone, [0, 6, 1, 2, 3, 4, 5]);
        assert_eq!(e.routing.split_active, [true, false, true]);
    }

    #[test]
    fn captured_state_has_no_sounding_voices_that_outlive_release() {
        let mut e = Stage4Engine::new(48_000.0);
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        for _ in 0..512 {
            e.render_frame();
        }
        let state = e.capture_state();
        let mut restored = Stage4Engine::new(48_000.0);
        restored.apply_state(state);
        let tail: Vec<f32> = (0..48_000 * 6)
            .map(|_| restored.render_frame()[0])
            .collect();
        assert!(tail.iter().rev().take(512).all(|x| x.abs() < 1e-3));
    }

    #[test]
    fn swap_state_moves_the_keyboard_zones_with_the_scene() {
        let mut e = Stage4Engine::new(48_000.0);
        e.routing.kb_zone = [0, 6, 1, 2, 3, 4, 5];
        e.routing.split_active = [true, false, true];
        let mut stored = e.capture_state();
        e.routing.kb_zone = [5; 7];
        e.routing.split_active = [false; 3];
        e.swap_state(&mut stored, StateMask::SCENE);
        assert_eq!(e.routing.kb_zone, [0, 6, 1, 2, 3, 4, 5]);
        assert_eq!(e.routing.split_active, [true, false, true]);
        e.swap_state(&mut stored, StateMask::SCENE);
        assert_eq!(e.routing.kb_zone, [5; 7], "undo");
        assert_eq!(e.routing.split_active, [false; 3], "undo");
    }
}
