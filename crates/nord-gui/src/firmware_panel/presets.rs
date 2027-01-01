//! Presets of the firmware bar: the whole-engine sets and the per-engine Classic / Firmware
//! buttons. A per-engine preset copies only that engine's fields from the whole-engine preset,
//! so the other engines keep what the user picked.

use nord_core::render_opts::FirmwareOptions;

/// Engine group with its own Classic / Firmware preset buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// Tone source, B3 / Farfisa stages, rotary, Leslie, level.
    Organ,
    /// Level law, bus scale, layer law.
    Piano,
    /// Chain, stages, P table, filter, measured laws, shape, sample kernel / pitch, layer law.
    Synth,
    /// Amp path and every firmware FX port.
    Fx,
}

/// Pre-firmware engine: `--legacy-all` plus the engine amp path.
pub fn classic() -> FirmwareOptions {
    FirmwareOptions {
        amp_path: Some(false),
        ..FirmwareOptions::legacy_all()
    }
}

/// Every verified firmware path (`--firmware-all`).
pub fn firmware() -> FirmwareOptions {
    // the file backed organ tables are on by default too (D1314a)
    FirmwareOptions::firmware_all().with_default_organ_tables()
}

/// Copies the fields of `engine` from `src` into `dst`.
pub fn copy_engine(dst: &mut FirmwareOptions, src: &FirmwareOptions, engine: Engine) {
    match engine {
        Engine::Organ => {
            dst.tone_source = src.tone_source;
            dst.legacy_vox = src.legacy_vox;
            dst.legacy_b3 = src.legacy_b3;
            dst.b3_tail = src.b3_tail;
            dst.farfisa_vibrato = src.farfisa_vibrato;
            dst.pipe_vibrato = src.pipe_vibrato;
            dst.organ_key_click = src.organ_key_click;
            dst.b3_weight_step = src.b3_weight_step;
            dst.pipe_key_click = src.pipe_key_click;
            dst.vox_key_queue = src.vox_key_queue;
            dst.b3_wheel_law = src.b3_wheel_law;
            dst.b3_key_weights = src.b3_key_weights;
            dst.b3_percussion_weights = src.b3_percussion_weights;
            dst.pipe_steps = src.pipe_steps;
            dst.farfisa_processor = src.farfisa_processor;
            dst.b3_bass_processor = src.b3_bass_processor;
            dst.b3_bass_exact = src.b3_bass_exact;
            dst.b3_bass_leak = src.b3_bass_leak;
            dst.percussion_b3_only = src.percussion_b3_only;
            dst.b3_percussion_soft_dry = src.b3_percussion_soft_dry;
            dst.b3_top_fold = src.b3_top_fold;
            dst.leslie_rotor_period = src.leslie_rotor_period;
            dst.b3_processor = src.b3_processor;
            dst.b3_voice_alloc = src.b3_voice_alloc;
            dst.b3_percussion_gain = src.b3_percussion_gain;
            dst.b3_percussion_envelope = src.b3_percussion_envelope;
            dst.vox_vibrato_program = src.vox_vibrato_program;
            dst.leslie_program_fields = src.leslie_program_fields;
            dst.rotary_drive = src.rotary_drive;
            dst.organ_level = src.organ_level;
            dst.leslie_firmware = src.leslie_firmware;
            dst.leslie_gain_mdb = src.leslie_gain_mdb;
            dst.leslie_ring = src.leslie_ring;
            dst.leslie_bus = src.leslie_bus;
            dst.organ_octave_limit = src.organ_octave_limit;
            dst.pipe2_wave = src.pipe2_wave;
            dst.b3_scanner_only = src.b3_scanner_only;
            dst.pipe_velocity = src.pipe_velocity;
            dst.b3_chain_swell = src.b3_chain_swell;
            dst.measured_tick = src.measured_tick;
        }
        Engine::Piano => {
            dst.piano_firmware_level = src.piano_firmware_level;
            dst.piano_octave_limit = src.piano_octave_limit;
            dst.piano_stream_edges = src.piano_stream_edges;
            dst.piano_top_undamped = src.piano_top_undamped;
            dst.piano_key_up = src.piano_key_up;
            dst.piano_hold_decay = src.piano_hold_decay;
            dst.piano_harpsichord_touch = src.piano_harpsichord_touch;
            dst.piano_dyn_comp_law = src.piano_dyn_comp_law;
            dst.piano_clav_release = src.piano_clav_release;
            dst.piano_bus_scale = src.piano_bus_scale;
            dst.piano_touch = src.piano_touch;
            dst.piano_pedal_voices = src.piano_pedal_voices;
            dst.piano_soft_pedal = src.piano_soft_pedal;
            dst.pedal_cc64 = src.pedal_cc64;
            dst.piano_pedal_restrike = src.piano_pedal_restrike;
            dst.piano_slew = src.piano_slew;
            dst.piano_chain_scale = src.piano_chain_scale;
            dst.piano_fx1 = src.piano_fx1;
            dst.piano_smp_ring = src.piano_smp_ring;
            dst.piano_layer_law = src.piano_layer_law;
            dst.classic_pedal_noise = src.classic_pedal_noise;
            dst.salamander_pedal_noise = src.salamander_pedal_noise;
        }
        Engine::Synth => {
            dst.synth_chain = src.synth_chain;
            dst.synth_stages = src.synth_stages;
            dst.synth_knob_laws = src.synth_knob_laws;
            dst.synth_velocity_fw = src.synth_velocity_fw;
            dst.synth_glide_law = src.synth_glide_law;
            dst.synth_arp_accent_law = src.synth_arp_accent_law;
            dst.synth_gate_pattern_start = src.synth_gate_pattern_start;
            dst.synth_fixed_osc_ctrl = src.synth_fixed_osc_ctrl;
            dst.synth_fw_resonance = src.synth_fw_resonance;
            dst.synth_res_smooth = src.synth_res_smooth;
            dst.synth_pure_waves = src.synth_pure_waves;
            dst.synth_ladder_law = src.synth_ladder_law;
            dst.synth_ladder_rate = src.synth_ladder_rate;
            dst.synth_ladder_oversample = src.synth_ladder_oversample;
            dst.synth_osc_pre_filter = src.synth_osc_pre_filter;
            dst.synth_fw_env_law_ladder = src.synth_fw_env_law_ladder;
            dst.synth_fw_lfo_law = src.synth_fw_lfo_law;
            dst.synth_osc_env_morph = src.synth_osc_env_morph;
            dst.synth_osc_env_linear_attack = src.synth_osc_env_linear_attack;
            dst.synth_p = src.synth_p;
            dst.filter_engine = src.filter_engine;
            dst.measured_laws = src.measured_laws;
            dst.synth_shape_milli = src.synth_shape_milli;
            dst.sample_kernel_key = src.sample_kernel_key;
            dst.sample_pitch_fw = src.sample_pitch_fw;
            dst.sample_unison_fw = src.sample_unison_fw;
            dst.sample_slots_fw = src.sample_slots_fw;
            dst.sample_loop_fw = src.sample_loop_fw;
            dst.sample_deemphasis = src.sample_deemphasis;
            dst.sample_voice_eq = src.sample_voice_eq;
            dst.sample_vel_filter = src.sample_vel_filter;
            dst.synth_fw_osc_ctrl = src.synth_fw_osc_ctrl;
            dst.synth_osc_ctrl_env_velocity = src.synth_osc_ctrl_env_velocity;
            dst.synth_mono_return_law = src.synth_mono_return_law;
            dst.synth_mono_hold_window = src.synth_mono_hold_window;
            dst.synth_mono_restart = src.synth_mono_restart;
            dst.sample_zone_fw = src.sample_zone_fw;
            dst.seamless_sound_change = src.seamless_sound_change;
            dst.synth_layer_law = src.synth_layer_law;
            dst.measured_tick = src.measured_tick;
            dst.synth_sustain_pedal = src.synth_sustain_pedal;
            dst.legacy_organ_sustain_pedal = src.legacy_organ_sustain_pedal;
            dst.firmware_morph = src.firmware_morph;
            dst.arp_firmware = src.arp_firmware;
            dst.arp_firmware_gate = src.arp_firmware_gate;
            dst.synth_arp_step_law = src.synth_arp_step_law;
            dst.synth_arp_late_key = src.synth_arp_late_key;
            dst.synth_knob_words = src.synth_knob_words;
            dst.synth_arp_range_law = src.synth_arp_range_law;
            dst.synth_fw_voice_pool = src.synth_fw_voice_pool;
            dst.program_kb_hold = src.program_kb_hold;
            dst.program_performance = src.program_performance;
            dst.synth_pstick_law = src.synth_pstick_law;
            dst.program_extern = src.program_extern;
            dst.synth_fw_lfo_gen = src.synth_fw_lfo_gen;
            dst.synth_sample_silence = src.synth_sample_silence;
            dst.synth_unison_weights = src.synth_unison_weights;
            dst.synth_layer_pan = src.synth_layer_pan;
            dst.synth_settled_rates = src.synth_settled_rates;
            dst.synth_lfo_clock = src.synth_lfo_clock;
            dst.synth_vibrato_law = src.synth_vibrato_law;
            dst.synth_fw_fm = src.synth_fw_fm;
            dst.synth_filter_drive = src.synth_filter_drive;
            dst.synth_fw_cutoff = src.synth_fw_cutoff;
            dst.synth_drive_filter_off = src.synth_drive_filter_off;
            dst.synth_filter_2f = src.synth_filter_2f;
            dst.synth_lfo_unipolar = src.synth_lfo_unipolar;
            dst.synth_lfo_pitch_unipolar = src.synth_lfo_pitch_unipolar;
            dst.synth_stage3 = src.synth_stage3;
            dst.synth_stage_unison = src.synth_stage_unison;
            dst.legacy_synth_stage_unison = src.legacy_synth_stage_unison;
        }
        Engine::Fx => {
            dst.fx = src.fx;
            dst.amp_path = src.amp_path;
            dst.fx_rate_match = src.fx_rate_match;
        }
    }
}

/// Applies the Classic (`firmware == false`) or Firmware preset to one engine.
pub fn apply_engine(o: &mut FirmwareOptions, engine: Engine, firmware_set: bool) {
    let src = if firmware_set { firmware() } else { classic() };
    copy_engine(o, &src, engine);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGINES: [Engine; 4] = [Engine::Organ, Engine::Piano, Engine::Synth, Engine::Fx];

    #[test]
    fn the_organ_copy_carries_the_percussion_switches() {
        let mut src = classic();
        src.b3_percussion_gain = Some(true);
        src.b3_percussion_envelope = Some(true);
        let mut dst = classic();
        copy_engine(&mut dst, &src, Engine::Organ);
        assert_eq!(dst.b3_percussion_gain, Some(true));
        assert_eq!(dst.b3_percussion_envelope, Some(true));
    }

    #[test]
    fn the_organ_copy_carries_the_file_backed_tables() {
        let mut src = classic();
        src.b3_wheel_law = Some(true);
        src.b3_key_weights = Some(true);
        src.b3_percussion_weights = Some(true);
        let mut dst = classic();
        copy_engine(&mut dst, &src, Engine::Organ);
        assert_eq!(dst.b3_wheel_law, Some(true));
        assert_eq!(dst.b3_key_weights, Some(true));
        assert_eq!(dst.b3_percussion_weights, Some(true));
    }

    #[test]
    fn a_synth_preset_resets_the_sample_tail_filter() {
        let mut o = classic();
        o.sample_deemphasis = true;
        apply_engine(&mut o, Engine::Piano, false);
        assert!(o.sample_deemphasis);
        apply_engine(&mut o, Engine::Synth, false);
        assert!(!o.sample_deemphasis);
    }

    #[test]
    fn the_organ_copy_carries_the_chain_operand_switches() {
        let mut src = classic();
        src.pipe_velocity = true;
        src.b3_chain_swell = true;
        let mut dst = classic();
        copy_engine(&mut dst, &src, Engine::Piano);
        assert!(!dst.pipe_velocity && !dst.b3_chain_swell, "organ only");
        copy_engine(&mut dst, &src, Engine::Organ);
        assert!(dst.pipe_velocity && dst.b3_chain_swell);
        apply_engine(&mut dst, Engine::Organ, false);
        assert!(!dst.pipe_velocity && !dst.b3_chain_swell, "preset reset");
    }

    #[test]
    fn engine_presets_compose_to_the_whole_presets() {
        for (fw, whole) in [(true, firmware()), (false, classic())] {
            let mut o = if fw { classic() } else { firmware() };
            // engine-wide settings: only the whole presets change them
            o.firmware_routing = whole.firmware_routing;
            o.program_transpose = whole.program_transpose;
            o.tap_tempo = whole.tap_tempo;
            o.pedal_gain_law = whole.pedal_gain_law;
            o.control_laws = whole.control_laws;
            o.output_limiter = whole.output_limiter;
            o.master_volume_smooth = whole.master_volume_smooth;
            o.midi_cc = whole.midi_cc;
            for e in ENGINES {
                apply_engine(&mut o, e, fw);
            }
            assert_eq!(o, whole, "firmware={fw}");
        }
    }

    #[test]
    fn the_engine_buttons_keep_the_limiter_choice() {
        for keep in [false, true] {
            let mut o = firmware();
            o.output_limiter = keep;
            for e in ENGINES {
                apply_engine(&mut o, e, false);
                apply_engine(&mut o, e, true);
                assert_eq!(o.output_limiter, keep);
            }
        }
    }

    #[test]
    fn classic_restores_every_default_flip() {
        // D142 synth velocity, D165 piano Touch, D166 arpeggiator walk and morph law
        let c = classic();
        assert!(!c.synth_velocity_fw && !c.piano_touch);
        // D262: the pedal-down firmware voice list is a default flip too (issue #679).
        assert!(!c.piano_pedal_voices && firmware().piano_pedal_voices);
        // D1314: the ported switches are default flips too.
        assert!(c.vox_key_queue == Some(false) && firmware().vox_key_queue.is_none());
        assert!(!c.synth_glide_law && firmware().synth_glide_law);
        assert!(!c.synth_arp_accent_law && firmware().synth_arp_accent_law);
        assert!(!c.synth_fw_voice_pool && firmware().synth_fw_voice_pool);
        assert!(!c.synth_layer_pan && firmware().synth_layer_pan);
        assert!(!c.program_kb_hold && firmware().program_kb_hold);
        assert!(!c.program_performance && firmware().program_performance);
        assert!(!c.synth_pstick_law && firmware().synth_pstick_law);
        assert!(!c.synth_fixed_osc_ctrl && firmware().synth_fixed_osc_ctrl);
        // D281: the verified piano layer level law is a default flip too.
        assert!(!c.piano_layer_law && firmware().piano_layer_law);
        // D279: the CC64 law and the soft pedal law are default flips too.
        assert!(!c.pedal_cc64 && !c.piano_soft_pedal);
        assert!(firmware().pedal_cc64 && firmware().piano_soft_pedal);
        // D282: the pedal re-strike hold is a default flip too.
        assert!(!c.piano_pedal_restrike && firmware().piano_pedal_restrike);
        // D292: the Vox firmware source is a default flip too (`legacy_vox` is the opt-out).
        assert!(c.legacy_vox && !firmware().legacy_vox);
        // D1314b: the second set of ported switches.
        let f = firmware();
        assert!(!c.piano_stream_edges && f.piano_stream_edges);
        assert!(!c.organ_octave_limit && f.organ_octave_limit);
        assert!(!c.piano_octave_limit && f.piano_octave_limit);
        assert!(!c.synth_fw_osc_ctrl && f.synth_fw_osc_ctrl);
        assert!(!c.synth_osc_ctrl_env_velocity && f.synth_osc_ctrl_env_velocity);
        assert!(!c.synth_mono_return_law && f.synth_mono_return_law);
        assert!(!c.sample_deemphasis && f.sample_deemphasis);
        assert_eq!(c.pipe2_wave, Some(false));
        // D225: the B3 generator is a default flip too (`legacy_b3` is the opt-out).
        assert!(c.legacy_b3 && !firmware().legacy_b3);
        assert!(!c.arp_firmware && !c.arp_firmware_gate && !c.firmware_morph);
        // D223: the firmware resonance position is a default flip too.
        assert!(!c.synth_fw_resonance && firmware().synth_fw_resonance);
        // D276: the Ladder24 cutoff law is a default flip too.
        assert!(!c.synth_ladder_law && firmware().synth_ladder_law);
        // D363: the exact Ladder24 pole and the oscillator constant ahead of the filter are default flips too.
        assert!(!c.synth_ladder_rate && firmware().synth_ladder_rate);
        assert!(!c.synth_osc_pre_filter && firmware().synth_osc_pre_filter);
        // D2160: the firmware cutoff path is a default flip too, and the Synth buttons copy it.
        assert!(!c.synth_fw_cutoff && firmware().synth_fw_cutoff);
        let mut synth = firmware();
        apply_engine(&mut synth, Engine::Synth, false);
        assert!(!synth.synth_fw_cutoff);
        // D326: the firmware cutoff LFO law is a default flip too.
        assert!(!c.synth_fw_lfo_law && firmware().synth_fw_lfo_law);
        // D322: the firmware Env To Pitch law is a default flip too.
        assert!(!c.synth_osc_env_morph && firmware().synth_osc_env_morph);
        // D176: the rate-matched amp is on by default and in the Firmware preset, off in Classic.
        assert!(!c.fx_rate_match && firmware().fx_rate_match);
        assert!(FirmwareOptions::default().fx_rate_match);
        let f = firmware();
        assert!(f.synth_velocity_fw && f.piano_touch && f.arp_firmware && f.firmware_morph);
        let mut o = f;
        for e in ENGINES {
            apply_engine(&mut o, e, false);
        }
        assert!(!o.synth_velocity_fw && !o.piano_touch && !o.arp_firmware && !o.firmware_morph);
    }

    #[test]
    fn the_organ_preset_copies_the_key_click_switch() {
        let mut o = FirmwareOptions {
            organ_key_click: Some(false),
            ..classic()
        };
        apply_engine(&mut o, Engine::Organ, true);
        assert_eq!(
            o.organ_key_click, None,
            "the preset restores the click-on default"
        );
    }

    #[test]
    fn an_engine_preset_leaves_the_other_engines_alone() {
        let mut o = FirmwareOptions {
            leslie_firmware: true,
            piano_layer_law: true,
            sample_pitch_fw: true,
            ..classic()
        };
        apply_engine(&mut o, Engine::Fx, true);
        assert!(o.fx == FirmwareOptions::firmware_all().fx && o.amp_path.is_none());
        assert!(o.leslie_firmware && o.piano_layer_law && o.sample_pitch_fw);
        apply_engine(&mut o, Engine::Synth, false);
        assert!(!o.sample_pitch_fw && o.leslie_firmware, "synth reset only");
        apply_engine(&mut o, Engine::Organ, false);
        assert!(!o.leslie_firmware && o.piano_layer_law);
        apply_engine(&mut o, Engine::Piano, false);
        assert!(!o.piano_layer_law);
    }
}
