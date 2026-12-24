//! `SynthLayer::osc_ctrl_fixed`: WAVE and PURE pulse sounds ignore Osc Ctrl (OQ67).

use super::*;

fn render(set: impl Fn(&mut SynthLayer)) -> Vec<f32> {
    let mut s = SynthLayer::new(48_000.0);
    // the firmware Osc Ctrl law implies fixed waves, so it would hide this switch
    s.fw_osc_ctrl = false;
    set(&mut s);
    s.note_on(48, 100);
    (0..4_800).map(|_| s.render_frame()[0]).collect()
}

fn pulse(ctrl_width: f32, fixed: bool) -> Vec<f32> {
    render(|s| {
        s.waveform = VaWaveform::Pulse;
        s.pure_pulse_width = Some(0.33);
        s.pulse_width = ctrl_width;
        s.osc_ctrl_fixed = fixed;
    })
}

fn wave(position: f32, fixed: bool) -> Vec<f32> {
    render(|s| {
        s.osc_mode = SynthOscMode::Wavetable;
        s.wavetable_index = 3;
        s.wavetable_position = position;
        s.osc_ctrl_fixed = fixed;
    })
}

#[test]
fn a_pure_pulse_keeps_its_width_when_fixed() {
    assert_eq!(pulse(0.06, true), pulse(0.33, true));
    assert_ne!(pulse(0.06, false), pulse(0.33, false));
}

#[test]
fn a_wave_sound_ignores_the_position_when_fixed() {
    assert_eq!(wave(0.8, true), wave(0.0, false));
    assert_ne!(wave(0.8, false), wave(0.0, false));
}

#[test]
fn the_osc_ctrl_lfo_is_inert_on_a_fixed_pulse() {
    let lfo = |fixed| {
        render(|s| {
            s.waveform = VaWaveform::Pulse;
            s.pure_pulse_width = Some(0.5);
            s.lfo_dest = LfoDestination::OscCtrl;
            s.lfo_amount = 1.0;
            s.lfo_rate_hz = 20.0;
            s.osc_ctrl_fixed = fixed;
        })
    };
    let still = render(|s| {
        s.waveform = VaWaveform::Pulse;
        s.lfo_dest = LfoDestination::OscCtrl;
    });
    assert_eq!(lfo(true), still);
    assert_ne!(lfo(false), still);
}

#[test]
fn a_new_layer_is_fixed_and_the_legacy_layer_is_not() {
    assert!(SynthLayer::new(48_000.0).osc_ctrl_fixed);
    assert!(!SynthLayer::legacy(48_000.0).osc_ctrl_fixed);
}

#[test]
fn a_program_load_marks_only_pure_pulse_waves() {
    let load = |category, wave, waveform| {
        let mut dec = crate::cbin::SynthLayerDecoded {
            osc_mode: SynthOscMode::Analog,
            osc_category: category,
            osc_wave: wave,
            waveform,
            ..Default::default()
        };
        dec.detune = 7.0;
        let mut s = SynthLayer::new(48_000.0);
        let mut morph = crate::morph::MorphParameter::new(0.0);
        crate::synth_params::apply_decoded_layer(&mut s, &mut morph, &dec);
        s.pure_pulse_width
    };
    assert_eq!(load(0, 4, VaWaveform::Pulse), Some(0.33));
    assert_eq!(load(0, 5, VaWaveform::Pulse), Some(0.10));
    assert_eq!(load(0, 3, VaWaveform::Pulse), Some(0.5));
    assert_eq!(load(0, 2, VaWaveform::Saw), None);
}

#[test]
fn an_osc_ctrl_write_after_load_keeps_the_fixed_width() {
    // What the wheel morph does (`synth_morph::write_field`).
    let morphed = |fixed| {
        render(|s| {
            s.waveform = VaWaveform::Pulse;
            s.pure_pulse_width = Some(0.33);
            crate::synth_params::set_osc_ctrl(s, 0.9, 0.33);
            s.osc_ctrl_fixed = fixed;
        })
    };
    assert_eq!(morphed(true), pulse(0.33, false));
    assert_ne!(morphed(false), pulse(0.33, false));
}

#[test]
fn the_fixed_width_stays_out_of_sample_mode() {
    let sample = |fixed| {
        render(|s| {
            s.osc_mode = SynthOscMode::Sample;
            s.waveform = VaWaveform::Pulse;
            s.pure_pulse_width = Some(0.1);
            s.osc_ctrl_fixed = fixed;
        })
    };
    assert_eq!(sample(true), sample(false));
}

#[test]
fn a_loaded_pulse_33_stays_fixed_under_a_wheel_morph() {
    let dec = crate::cbin::SynthLayerDecoded {
        osc_mode: SynthOscMode::Analog,
        waveform: VaWaveform::Pulse,
        osc_category: 0,
        osc_wave: 4,
        osc_ctrl_morph: crate::cbin::presets::MorphDeltas {
            wheel: 0.9,
            aftertouch: 0.0,
            ctrl_pedal: 0.0,
        },
        ..Default::default()
    };
    // Program load then the wheel pushed up, as `engine::preset_load` and `engine::mix` do.
    let load = |fixed, wheel, fw_waves| {
        let mut s = SynthLayer::new(48_000.0);
        s.fw_osc_ctrl = false;
        // off: the engine's own pulse, whose width follows Osc Ctrl unless fixed
        s.fw_pure_waves = fw_waves;
        let mut cutoff = crate::morph::MorphParameter::new(0.0);
        let mut morph = crate::synth_morph::SynthMorphSet::from_decoded(&dec);
        crate::synth_params::apply_decoded_layer(&mut s, &mut cutoff, &dec);
        let ctrl = crate::morph::MorphControllers {
            mod_wheel: wheel,
            ..Default::default()
        };
        morph.apply(&ctrl, &mut s);
        s.osc_ctrl_fixed = fixed;
        let width = s.pulse_width;
        s.note_on(48, 100);
        let out: Vec<f32> = (0..4_800).map(|_| s.render_frame()[0]).collect();
        (width, out)
    };
    assert!(
        load(true, 1.0, false).0 < load(true, 0.0, false).0,
        "the morph moves the width"
    );
    assert_eq!(load(true, 1.0, false).1, load(true, 0.0, false).1);
    assert_ne!(load(false, 1.0, false).1, load(false, 0.0, false).1);
    // the firmware pulse (default, D1319) never reads Osc Ctrl
    assert_eq!(load(false, 1.0, true).1, load(false, 0.0, true).1);
}
