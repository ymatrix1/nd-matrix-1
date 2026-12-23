//! `SynthLayer::fw_shape_waves`: Shape saw on stage `0x12169D`; Shape triangle, which already
//! takes the firmware shape word.

use super::*;

fn layer(on: bool, knob: f32) -> SynthLayer {
    let mut s = SynthLayer::new(48_000.0);
    s.fw_shape_waves = on;
    s.supersaw_detune = knob;
    s
}

fn render(mut s: SynthLayer) -> Vec<f32> {
    s.note_on(48, 100);
    (0..4_800).map(|_| s.render_frame()[0]).collect()
}

fn shape_saw(on: bool, knob: f32) -> Vec<f32> {
    let mut s = layer(on, knob);
    s.waveform = VaWaveform::Saw;
    s.p_wave = PWave::from_category_wave(3, 1);
    s.strip_stage = FwStage::from_category_wave(3, 1);
    render(s)
}

fn shape_triangle(on: bool, knob: f32) -> Vec<f32> {
    let mut s = layer(on, knob);
    s.waveform = VaWaveform::Triangle;
    s.osc_shape_category = true;
    s.p_wave = PWave::from_category_wave(3, 0);
    render(s)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

#[test]
fn a_new_layer_has_the_switch_off() {
    assert!(!SynthLayer::new(48_000.0).fw_shape_waves);
}

#[test]
fn shape_saw_hears_osc_ctrl_only_with_the_switch() {
    assert_eq!(shape_saw(false, 0.0), shape_saw(false, 0.8));
    assert_ne!(shape_saw(true, 0.0), shape_saw(true, 0.8));
}

#[test]
fn shape_saw_at_knob_zero_is_as_loud_as_the_plain_saw() {
    let (off, on) = (rms(&shape_saw(false, 0.0)), rms(&shape_saw(true, 0.0)));
    assert!((on / off - 1.0).abs() < 0.05, "{on} against {off}");
}

#[test]
fn shape_triangle_already_takes_the_knob_as_its_shape_word() {
    let knob = 0.6;
    let mut explicit = layer(false, knob);
    explicit.waveform = VaWaveform::Triangle;
    explicit.osc_shape_category = true;
    explicit.p_wave = PWave::from_category_wave(3, 0);
    explicit.strip_shape = Some(knob);
    for on in [false, true] {
        assert_eq!(shape_triangle(on, knob), render(explicit.clone()), "{on}");
    }
}

#[test]
fn shape_saw_keeps_its_unison_with_the_switch() {
    let frames = |unison: u8| {
        let t = super::p_words::type_of(3, 1).expect("Shape saw type");
        let mut s = layer(true, 0.5);
        s.waveform = VaWaveform::Saw;
        s.p_wave = PWave::from_category_wave(3, 1);
        s.strip_stage = FwStage::from_category_wave(3, 1);
        s.stage_unison_words = stage_unison(t);
        assert!(s.stage_unison_words.is_some() && !s.stage_unison);
        s.unison = unison;
        s.note_on(48, 100);
        (0..4_800).map(|_| s.render_frame()).collect::<Vec<_>>()
    };
    let (one, two) = (frames(0), frames(2));
    assert_ne!(one, two);
    assert!(one.iter().all(|f| f[0] == f[1]));
    assert!(two.iter().any(|f| f[0] != f[1]), "Unison spreads in stereo");
}

#[test]
fn with_the_osc_ctrl_switch_too_the_lfo_reaches_the_shape_saw() {
    let run = |shape_on: bool, amount: f32| {
        let mut s = layer(shape_on, 0.3);
        s.waveform = VaWaveform::Saw;
        s.p_wave = PWave::from_category_wave(3, 1);
        s.strip_stage = FwStage::from_category_wave(3, 1);
        s.fw_osc_ctrl = true;
        s.lfo_dest = LfoDestination::OscCtrl;
        s.lfo_rate_hz = 20.0;
        s.lfo_amount = amount;
        render(s)
    };
    assert_ne!(run(true, 1.0), run(true, 0.0));
    // the plain saw of the Shape saw switch off never reads the control word
    assert_eq!(run(false, 1.0), run(false, 0.0));
}
