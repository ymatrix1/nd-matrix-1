//! The synth run options a layer takes over from the layer it replaces (Layer Init, Undo / Redo,
//! paste and recall).
//!
//! Run options come from the command line or the firmware panel (`FirmwareOptions`), not from the
//! program. A new run option on `SynthLayer` belongs in [`SynthLayer::keep_run_switches`]
//! (`engine/tests_layer_init_keeps.rs` checks it).

use super::SynthLayer;

impl SynthLayer {
    /// Takes over the run options of `old`, the layer this fresh one replaces. Plain field writes.
    pub(crate) fn keep_run_switches(&mut self, old: &SynthLayer) {
        // engine paths
        self.gain_dezipper = old.gain_dezipper;
        self.strip_key_velocity = old.strip_key_velocity;
        self.saw_model = old.saw_model;
        self.fw_osc_stage_rate = old.fw_osc_stage_rate;
        self.filter_engine = old.filter_engine;
        self.chain = old.chain;
        self.measured_tick = old.measured_tick;
        self.measured_laws = old.measured_laws;
        self.firmware_restrike = old.firmware_restrike;
        self.age_frame = old.age_frame;
        self.set_fw_voice_pool(old.fw_voice_pool);
        self.sample_silence = old.sample_silence;
        // oscillator stages and their parameter words
        self.strip_stages = old.strip_stages;
        self.fw_shape_waves = old.fw_shape_waves;
        self.osc_env_linear_attack = old.osc_env_linear_attack;
        self.fw_rare_waves = old.fw_rare_waves;
        self.strip_shape = old.strip_shape;
        self.p_block = old.p_block;
        self.p_table = old.p_table;
        self.wave_bank = old.wave_bank;
        self.fw_fm_voice = old.fw_fm_voice;
        self.fm_note_phases = old.fm_note_phases;
        self.osc_ctrl_fixed = old.osc_ctrl_fixed;
        self.fw_pure_waves = old.fw_pure_waves;
        self.osc_ctrl_env_fw_velocity = old.osc_ctrl_env_fw_velocity;
        self.fw_osc_ctrl = old.fw_osc_ctrl;
        self.octave_fw_limit = old.octave_fw_limit;
        self.fw_osc_pre_filter = old.fw_osc_pre_filter;
        // unison
        self.unison_gain = old.unison_gain;
        self.unison_fw_weights = old.unison_fw_weights;
        self.fm_unison = old.fm_unison;
        self.stage_unison = old.stage_unison;
        self.unison_sync = old.unison_sync;
        self.voice_channels = old.voice_channels;
        self.layer_pan_law = old.layer_pan_law;
        self.mono_restart = old.mono_restart;
        self.stage_unison_phases
            .clone_from(&old.stage_unison_phases);
        // filter
        self.fw_filter_law = old.fw_filter_law;
        self.fw_filter_drive = old.fw_filter_drive;
        self.fw_drive_filter_off = old.fw_drive_filter_off;
        self.fw_filter_2f = old.fw_filter_2f;
        self.ladder_makeup.clone_from(&old.ladder_makeup);
        self.super_lp24_scale = old.super_lp24_scale;
        self.fw_resonance = old.fw_resonance;
        self.fw_res_smooth = old.fw_res_smooth;
        self.filter_type_gain = old.filter_type_gain;
        self.fw_stage3 = old.fw_stage3;
        self.fw_ladder_law = old.fw_ladder_law;
        self.fw_ladder_rate = old.fw_ladder_rate;
        self.fw_ladder_host_rate = old.fw_ladder_host_rate;
        self.fw_ladder_oversample = old.fw_ladder_oversample;
        // envelopes, LFO, knobs, glide and arpeggiator
        self.fw_env_law = old.fw_env_law;
        self.fw_env_law_ladder = old.fw_env_law_ladder;
        self.fw_adr_law = old.fw_adr_law;
        self.settled_rates = old.settled_rates;
        self.fw_lfo_law = old.fw_lfo_law;
        self.fw_lfo_unipolar = old.fw_lfo_unipolar;
        self.fw_lfo_pitch_unipolar = old.fw_lfo_pitch_unipolar;
        self.fw_vibrato_law = old.fw_vibrato_law;
        // ASSUMED: a layer that only now gets the switch (Layer Init, Sound Init, a restored
        // layer) starts where a program load does
        self.set_fw_lfo_gen(old.fw_lfo_gen);
        self.lfo_program_clock = old.lfo_program_clock;
        self.knob_laws = old.knob_laws;
        self.knob_words = old.knob_words;
        self.fw_cutoff = old.fw_cutoff;
        self.glide_law = old.glide_law;
        self.mono_return_law = old.mono_return_law;
        self.mono_hold_window = old.mono_hold_window;
        self.arp_firmware_walk = old.arp_firmware_walk;
        self.arp_firmware_gate = old.arp_firmware_gate;
        self.gate_pattern_start = old.gate_pattern_start;
        self.arp_accent_law = old.arp_accent_law;
        self.set_arp_range_law(old.arp_range_law);
        self.set_arp_step_law(old.arp_step_law);
        self.arp_late_key = old.arp_late_key;
        // samples and velocity
        self.sample_kernel_by_key = old.sample_kernel_by_key;
        self.sample_zone_fw = old.sample_zone_fw;
        self.cut_on_sound_change = old.cut_on_sound_change;
        self.sample_pitch_fw = old.sample_pitch_fw;
        self.sample_unison_fw = old.sample_unison_fw;
        self.sample_slots_fw = old.sample_slots_fw;
        self.sample_deemphasis = old.sample_deemphasis;
        self.sample_map_gain = old.sample_map_gain;
        self.sample_loop_fw = old.sample_loop_fw;
        self.keep_sample_voice_eq(old);
        self.keep_sample_vel_filter(old);
        self.sample_string_release = old.sample_string_release;
        self.firmware_velocity = old.firmware_velocity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_move_over_and_the_sound_does_not() {
        let mut old = SynthLayer::new(48_000.0);
        old.fw_ladder_rate = true;
        old.sample_pitch_fw = false;
        old.sample_unison_fw = true;
        old.sample_slots_fw = true;
        old.sample_deemphasis = true;
        old.sample_loop_fw = false;
        old.sample_string_release = true;
        old.cutoff_hz = 777.0;
        let mut fresh = SynthLayer::new(48_000.0);
        let cutoff = fresh.cutoff_hz;
        fresh.keep_run_switches(&old);
        assert!(fresh.fw_ladder_rate && !fresh.sample_pitch_fw && fresh.sample_deemphasis);
        assert!(!fresh.sample_loop_fw && fresh.sample_unison_fw && fresh.sample_slots_fw);
        assert!(fresh.sample_string_release);
        assert_eq!(fresh.cutoff_hz, cutoff);
    }
}
