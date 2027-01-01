//! The piano run options a layer takes over from the layer it replaces (Layer Init, Undo / Redo,
//! paste and recall).
//!
//! Run options come from the command line or the firmware panel (`FirmwareOptions`), not from the
//! program. A new run option on `PianoLayer` belongs in [`PianoLayer::keep_run_switches`]
//! (`engine/tests_layer_init_keeps.rs` checks it).

use super::PianoLayer;

impl PianoLayer {
    /// Takes over the run options of `old`, the layer this fresh one replaces. Plain field writes;
    /// call it before loading the sound.
    pub(crate) fn keep_run_switches(&mut self, old: &PianoLayer) {
        self.type_gating = old.type_gating;
        self.firmware_velocity_level = old.firmware_velocity_level;
        self.firmware_touch = old.firmware_touch;
        self.firmware_slew = old.firmware_slew;
        self.firmware_dyn_comp = old.firmware_dyn_comp;
        self.firmware_dyn_comp_law = old.firmware_dyn_comp_law;
        self.firmware_extra_mute = old.firmware_extra_mute;
        self.firmware_harpsichord_touch = old.firmware_harpsichord_touch;
        self.firmware_soft_release = old.firmware_soft_release;
        self.firmware_release_time = old.firmware_release_time;
        self.firmware_half_pedal = old.firmware_half_pedal;
        self.firmware_deemphasis = old.firmware_deemphasis;
        self.firmware_resonance_voices = old.firmware_resonance_voices;
        self.resonance_tables = old.resonance_tables.clone();
        self.resonance_tables_tried = old.resonance_tables_tried;
        self.firmware_shaped_release = old.firmware_shaped_release;
        self.firmware_clav_release = old.firmware_clav_release;
        self.shaped_tables = old.shaped_tables.clone();
        self.shaped_tables_tried = old.shaped_tables_tried;
        self.firmware_key_up = old.firmware_key_up;
        self.firmware_key_up_rate = old.firmware_key_up_rate;
        self.firmware_hold_decay = old.firmware_hold_decay;
        self.firmware_top_undamped = old.firmware_top_undamped;
        self.firmware_stream_edges = old.firmware_stream_edges;
        self.cut_on_sound_change = old.cut_on_sound_change;
        self.firmware_unison = old.firmware_unison;
        self.firmware_pedal_voices = old.firmware_pedal_voices;
        self.firmware_soft_pedal = old.firmware_soft_pedal;
        self.firmware_pedal_restrike = old.firmware_pedal_restrike;
        self.firmware_timbre_gain = old.firmware_timbre_gain;
        self.firmware_string_res = old.firmware_string_res;
        self.firmware_string_res_gate = old.firmware_string_res_gate;
        self.sample_interp = old.sample_interp;
        self.firmware_layer_law = old.firmware_layer_law;
        self.firmware_bus_scale = old.firmware_bus_scale;
        self.receiver_chain_scale = old.receiver_chain_scale;
        self.smp_ring_scale = old.smp_ring_scale;
        self.set_pedal_noise_seed(old.pedal_model.seed());
        self.pedal_model.set_voicing(old.pedal_model.voicing());
        self.pedal_model.set_in_scene(old.pedal_model.in_scene());
        // A stored layer may carry a knock or rumble from when it was captured.
        self.silence_pedal_noise();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_move_over_and_the_panel_does_not() {
        let mut old = PianoLayer::new(48_000.0);
        old.firmware_touch = false;
        old.smp_ring_scale = true;
        old.unison = 3;
        old.set_salamander_pedal_noise(true);
        let mut fresh = PianoLayer::new(48_000.0);
        let unison = fresh.unison;
        fresh.keep_run_switches(&old);
        assert!(!fresh.firmware_touch && fresh.smp_ring_scale);
        assert!(fresh.salamander_pedal_noise());
        old.set_classic_pedal_noise(true);
        fresh.keep_run_switches(&old);
        fresh.set_pedal_noise_seed(old.pedal_model.seed() + 1);
        assert!(fresh.classic_pedal_noise(), "a new seed keeps the voicing");
        assert_eq!(fresh.unison, unison);
    }
}
