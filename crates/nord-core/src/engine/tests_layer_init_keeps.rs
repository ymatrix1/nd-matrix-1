//! Layer Init and Sound Init keep what is not program state: the Global menu values and the run options. The
//! reference is a Layer Init followed by the settings, so an option field added later fails here
//! until the fresh layer takes it over.

use super::*;
use crate::fx::RingAdvance;
use crate::organ::{DrawbarLaw, OutputLevel, ToneWheelSource, VibratoLink, WeightMode};
use crate::piano::SampleInterp;
use crate::render_opts::{FirmwareOptions, RotaryDrive};
use crate::synth::{FilterEngine, PSpec, SawModel};

/// The opt-ins that neither `firmware_all` nor `legacy_all` switches.
pub(super) fn opt_ins(synth_p: PSpec) -> FirmwareOptions {
    FirmwareOptions {
        piano_fx1_front: true,
        sample_map_gain: true,
        organ_drawbar_morph: true,
        tone_source: Some(ToneWheelSource::Legacy),
        filter_engine: Some(FilterEngine::Firmware),
        organ_key_click: Some(false),
        b3_weight_step: true,
        pipe_key_click: Some(false),
        b3_tail: Some(false),
        rotary_drive: RotaryDrive::Unity,
        rotary_cabinet: true,
        organ_octave_limit: true,
        pipe_velocity: true,
        b3_chain_swell: true,
        piano_octave_limit: true,
        piano_bus_scale: true,
        piano_chain_scale: true,
        piano_fx1: true,
        piano_smp_ring: true,
        piano_slew: true,
        piano_dyn_comp: true,
        piano_dyn_comp_law: true,
        piano_extra_mute: true,
        piano_harpsichord_touch: true,
        piano_soft_release: true,
        piano_string_res_gate: true,
        piano_release_time: true,
        piano_key_up_rate: true,
        piano_half_pedal: true,
        piano_shaped_release: true,
        piano_resonance_voices: true,
        piano_deemphasis: true,
        piano_key_up: true,
        piano_stream_edges: true,
        piano_top_undamped: true,
        piano_unison: true,
        piano_type_gating: true,
        piano_timbre_gain: true,
        sample_pitch_fw: false,
        sample_unison_fw: true,
        sample_slots_fw: true,
        sample_deemphasis: true,
        sample_loop_fw: false,
        sample_voice_eq: Some(true),
        sample_vel_filter: Some(true),
        sample_string_release: true,
        program_fx_global: true,
        program_performance: true,
        zone_transposed_key: true,
        measured_laws: true,
        synth_p: Some(synth_p),
        synth_shape_milli: Some(300),
        synth_filter_law_milli: Some(900),
        synth_super_lp24_milli: Some(3_000),
        synth_unison_gain_milli: Some(700),
        synth_unison_weights: true,
        synth_stage_unison: true,
        synth_unison_sync: true,
        synth_drive_filter_off: true,
        synth_filter_2f: true,
        synth_osc_stage_rate: true,
        synth_layer_pan: true,
        synth_voice_channels: true,
        synth_fm_unison: true,
        synth_filter_gain: true,
        synth_fw_env_law: true,
        synth_lfo_unipolar: true,
        synth_lfo_clock: true,
        synth_vibrato_law: true,
        synth_fw_lfo_gen: true,
        synth_fw_adr_law: true,
        synth_settled_rates: true,
        synth_stage3: true,
        synth_stages: true,
        synth_fw_shape: true,
        synth_osc_env_linear_attack: true,
        synth_fw_rare_waves: true,
        synth_legacy_ladder_step: true,
        synth_ladder_oversample: true,
        synth_wave_bank: true,
        synth_fw_fm: true,
        synth_fm_phases: true,
        synth_knob_words: true,
        synth_fw_cutoff: true,
        synth_fixed_osc_ctrl: true,
        synth_pure_waves: true,
        synth_fw_osc_ctrl: true,
        synth_octave_limit: true,
        synth_arp_range_law: true,
        synth_arp_step_law: true,
        synth_arp_late_key: true,
        synth_arp_accent_law: true,
        synth_gate_pattern_start: true,
        synth_glide_law: true,
        synth_fw_voice_pool: true,
        synth_sample_silence: false,
        synth_restrike: true,
        pedal_follows_panel: true,
        extern_octave: true,
        sustain_hold: true,
        velocity_curves: true,
        synth_mono_return_law: true,
        synth_filter_drive: true,
        synth_osc_ctrl_env_velocity: true,
        piano_string_res: true,
        salamander_pedal_noise: true,
        classic_pedal_noise: true,
        b3_wheel_law: Some(true),
        b3_key_weights: Some(true),
        b3_percussion_weights: Some(true),
        pipe_steps: Some(true),
        pipe2_wave: Some(true),
        vox_vibrato_program: Some(true),
        vox_key_queue: Some(true),
        farfisa_processor: Some(true),
        b3_bass_processor: Some(true),
        b3_bass_exact: Some(true),
        b3_bass_leak: Some(true),
        percussion_b3_only: Some(true),
        b3_percussion_soft_dry: false,
        b3_top_fold: false,
        b3_percussion_gain: Some(true),
        b3_percussion_envelope: Some(true),
        b3_processor: Some(true),
        b3_processor_fast: Some(true),
        b3_voice_alloc: Some(true),
        b3_scanner: Some(true),
        b3_scanner_only: Some(true),
        farfisa_vibrato: Some(true),
        leslie_program_fields: Some(true),
        pipe_vibrato: Some(true),
        master_stage: true,
        master_compressor: true,
        appendix_cc: true,
        fx_defaults: true,
        fx_defaults_reset: true,
        fx_defaults_reset7: true,
        fx_idle_skip: true,
        synth_sustain_pedal: true,
        legacy_organ_sustain_pedal: true,
        synth_noise_row_oracle: true,
        amp_path: Some(true),
        legacy_pump: true,
        organ_level: OutputLevel::Firmware,
        leslie_firmware: true,
        leslie_gain_mdb: 500,
        leslie_ring: RingAdvance::FROZEN,
        leslie_drive: true,
        leslie_bus: true,
        fx: crate::fx::FirmwareFx {
            delay_time_fade: true,
            ..FirmwareOptions::firmware_all().fx
        },
        ..FirmwareOptions::firmware_all()
    }
}

pub(super) fn option_sets() -> [(&'static str, FirmwareOptions); 4] {
    [
        ("default", FirmwareOptions::default()),
        ("legacy_all", FirmwareOptions::legacy_all()),
        ("opt_ins, P table", opt_ins(PSpec::Coupled)),
        ("opt_ins, P block", opt_ins(PSpec::Fitted)),
    ]
}

/// The Global menu values, the run options and the layer switches no `FirmwareOptions` field sets.
pub(super) fn set_all(e: &mut Stage4Engine, options: &FirmwareOptions) {
    e.set_global_settings(globals());
    options.apply_exact(e);
    if *options == FirmwareOptions::default() {
        return;
    }
    for s in [&mut e.synth_a, &mut e.synth_b, &mut e.synth_c] {
        s.gain_dezipper = true;
        s.strip_key_velocity = false;
        s.saw_model = SawModel::Firmware;
    }
    for p in [&mut e.piano_a, &mut e.piano_b] {
        p.sample_interp = SampleInterp::Cubic;
    }
    for o in [&mut e.organ_a, &mut e.organ_b] {
        o.drawbar_law = DrawbarLaw::Linear;
        o.weight_mode = WeightMode::Firmware;
        o.weight_level = 0.5;
        o.vibrato_link = VibratoLink::Manual;
    }
}

/// Every Global menu value a layer holds, away from its default.
pub(super) fn globals() -> GlobalSettings {
    GlobalSettings {
        fine_tune_cents: -30.0,
        piano_pedal_noise_db: 3.0,
        piano_string_res_db: -2.0,
        tonewheel_mode: TonewheelMode::Vintage2,
        organ_click_high: true,
        rotary_bass_percent: 70,
        ..GlobalSettings::default()
    }
}

/// Fails with the first differing line of the two `{:#?}` dumps (the whole dumps are megabytes).
pub(super) fn assert_same(what: &str, got: &dyn std::fmt::Debug, want: &dyn std::fmt::Debug) {
    let (got, want) = (format!("{got:#?}"), format!("{want:#?}"));
    if let Some((n, (g, w))) = got
        .lines()
        .zip(want.lines())
        .enumerate()
        .find(|(_, (g, w))| g != w)
    {
        panic!("{what}, line {n}: got `{}`, want `{}`", g.trim(), w.trim());
    }
    assert_eq!(got.len(), want.len(), "{what}");
}

#[test]
fn layer_init_keeps_the_global_settings_and_run_options() {
    for (name, options) in option_sets() {
        let set = |e: &mut Stage4Engine| set_all(e, &options);
        let mut kept = Box::new(Stage4Engine::new(48_000.0));
        set(&mut kept);
        kept.layer_init(LayerInitTarget::All);
        let mut reference = Box::new(Stage4Engine::new(48_000.0));
        reference.layer_init(LayerInitTarget::All);
        set(&mut reference);
        let at = |layer: &str| format!("{name}: {layer}");
        assert_same(&at("Synth A"), &kept.synth_a, &reference.synth_a);
        assert_same(&at("Synth B"), &kept.synth_b, &reference.synth_b);
        assert_same(&at("Synth C"), &kept.synth_c, &reference.synth_c);
        assert_same(&at("Piano A"), &kept.piano_a, &reference.piano_a);
        assert_same(&at("Piano B"), &kept.piano_b, &reference.piano_b);
        assert_same(&at("Organ A"), &kept.organ_a, &reference.organ_a);
        assert_same(&at("Organ B"), &kept.organ_b, &reference.organ_b);
        // a run option on the engine itself, not on a layer
        assert_eq!(
            kept.zone_transposed_key, options.zone_transposed_key,
            "{name}: zone test"
        );
    }
}

#[test]
fn sound_init_keeps_the_global_settings_and_run_options() {
    for (name, options) in [
        ("default", FirmwareOptions::default()),
        ("legacy_all", FirmwareOptions::legacy_all()),
        ("opt_ins, P table", opt_ins(PSpec::Coupled)),
        ("opt_ins, P block", opt_ins(PSpec::Fitted)),
    ] {
        let set = |e: &mut Stage4Engine| {
            e.set_global_settings(globals());
            options.apply_exact(e);
        };
        let init = |e: &mut Stage4Engine| (0..3).for_each(|layer| e.sound_init(layer));
        let mut kept = Box::new(Stage4Engine::new(48_000.0));
        set(&mut kept);
        init(&mut kept);
        let mut reference = Box::new(Stage4Engine::new(48_000.0));
        init(&mut reference);
        set(&mut reference);
        let at = |layer: &str| format!("Sound Init, {name}: {layer}");
        assert_same(&at("Synth A"), &kept.synth_a, &reference.synth_a);
        assert_same(&at("Synth B"), &kept.synth_b, &reference.synth_b);
        assert_same(&at("Synth C"), &kept.synth_c, &reference.synth_c);
    }
}
