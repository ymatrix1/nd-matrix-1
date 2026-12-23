//! Layer Init and Sound Init keep what is not program state: the Global menu values and the run options. The
//! reference is a Layer Init followed by the settings, so an option field added later fails here
//! until the fresh layer takes it over.

use super::*;
use crate::organ::ToneWheelSource;
use crate::render_opts::{FirmwareOptions, RotaryDrive};
use crate::synth::{FilterEngine, PSpec};

/// The opt-ins that neither `firmware_all` nor `legacy_all` switches.
fn opt_ins(synth_p: PSpec) -> FirmwareOptions {
    FirmwareOptions {
        tone_source: Some(ToneWheelSource::Legacy),
        filter_engine: Some(FilterEngine::Firmware),
        organ_key_click: Some(false),
        b3_tail: Some(false),
        rotary_drive: RotaryDrive::Unity,
        rotary_cabinet: true,
        piano_bus_scale: true,
        piano_chain_scale: true,
        piano_smp_ring: true,
        piano_slew: true,
        piano_dyn_comp: true,
        piano_key_up: true,
        piano_stream_edges: true,
        piano_unison: true,
        piano_type_gating: true,
        piano_timbre_gain: true,
        sample_pitch_fw: true,
        measured_laws: true,
        synth_p: Some(synth_p),
        synth_shape_milli: Some(300),
        synth_filter_law_milli: Some(900),
        synth_super_lp24_milli: Some(3_000),
        synth_unison_gain_milli: Some(700),
        synth_unison_weights: true,
        synth_stage_unison: true,
        synth_fm_unison: true,
        synth_filter_gain: true,
        synth_fw_env_law: true,
        synth_lfo_unipolar: true,
        synth_fw_lfo_gen: true,
        synth_fw_adr_law: true,
        synth_settled_rates: true,
        synth_stage3: true,
        synth_stages: true,
        synth_fw_shape: true,
        synth_legacy_ladder_step: true,
        synth_wave_bank: true,
        synth_fw_fm: true,
        synth_knob_words: true,
        synth_fw_cutoff: true,
        synth_fixed_osc_ctrl: true,
        synth_fw_osc_ctrl: true,
        synth_octave_limit: true,
        synth_arp_range_law: true,
        synth_arp_accent_law: true,
        synth_glide_law: true,
        ..FirmwareOptions::firmware_all()
    }
}

/// Every Global menu value a layer holds, away from its default.
fn globals() -> GlobalSettings {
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
fn assert_same(what: &str, got: &dyn std::fmt::Debug, want: &dyn std::fmt::Debug) {
    let (got, want) = (format!("{got:#?}"), format!("{want:#?}"));
    if let Some((n, (g, w))) = got
        .lines()
        .zip(want.lines())
        .enumerate()
        .find(|(_, (g, w))| g != w)
    {
        panic!(
            "{what}, line {n}: after the init `{}`, set `{}`",
            g.trim(),
            w.trim()
        );
    }
    assert_eq!(got.len(), want.len(), "{what}");
}

#[test]
fn layer_init_keeps_the_global_settings_and_run_options() {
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
