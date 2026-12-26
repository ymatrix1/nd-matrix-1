//! `SynthLayer::fw_osc_ctrl`: Osc Ctrl from the knob, the LFO and the oscillator envelope.

use super::*;

fn layer(stage: FwStage, on: bool) -> SynthLayer {
    let mut s = SynthLayer::new(48_000.0);
    s.strip_stage = Some(stage);
    s.fw_osc_ctrl = on;
    s.supersaw_detune = 0.3;
    s.fm_amount = 0.3;
    s.lfo_rate_hz = 20.0;
    s
}

fn render(mut s: SynthLayer) -> Vec<f32> {
    s.note_on(48, 100);
    (0..4_800).map(|_| s.render_frame()[0]).collect()
}

fn with_lfo(stage: FwStage, on: bool, amount: f32) -> Vec<f32> {
    let mut s = layer(stage, on);
    s.lfo_dest = LfoDestination::OscCtrl;
    s.lfo_amount = amount;
    render(s)
}

fn with_env(stage: FwStage, on: bool, amount: f32, to_pitch: bool) -> Vec<f32> {
    let mut s = layer(stage, on);
    s.osc_env_amount = amount;
    s.osc_env_to_pitch = to_pitch;
    render(s)
}

#[test]
fn a_new_layer_has_the_switch_on() {
    assert!(SynthLayer::new(48_000.0).fw_osc_ctrl);
}

#[test]
fn the_lfo_reaches_the_stages_only_when_on() {
    for stage in [FwStage::Sync2, FwStage::Shape3, FwStage::ShapeSine] {
        assert_eq!(with_lfo(stage, false, 1.0), with_lfo(stage, false, 0.0));
        assert_ne!(with_lfo(stage, true, 1.0), with_lfo(stage, true, 0.0));
    }
}

#[test]
fn the_envelope_reaches_the_stages_only_when_on_and_aimed_at_osc_ctrl() {
    let off = with_env(FwStage::Sync2, false, 0.6, false);
    assert_eq!(off, with_env(FwStage::Sync2, false, 0.0, false));
    assert_ne!(
        with_env(FwStage::Sync2, true, 0.6, false),
        with_env(FwStage::Sync2, true, 0.0, false)
    );
    // aimed at pitch it leaves the control word alone: the pitch path is the same as when off
    assert_eq!(
        with_env(FwStage::Sync2, true, 0.6, true),
        with_env(FwStage::Sync2, false, 0.6, true)
    );
}

#[test]
fn shape_square_follows_the_knob_when_on() {
    let knob = |on, k| {
        let mut s = layer(FwStage::ShapeSquare, on);
        s.supersaw_detune = k;
        render(s)
    };
    assert_eq!(knob(false, 0.1), knob(false, 0.9));
    assert_ne!(knob(true, 0.1), knob(true, 0.9));
    // knob at the old fixed word 0.5: same sound either way
    assert_eq!(knob(true, 0.5), knob(false, 0.5));
    assert_ne!(
        with_lfo(FwStage::ShapeSquare, true, 1.0),
        with_lfo(FwStage::ShapeSquare, true, 0.0)
    );
}

#[test]
fn the_shape_triangle_word_is_modulated_on_top_of_its_base() {
    let shaped = |on, amount| {
        let mut s = SynthLayer::new(48_000.0);
        s.osc_shape_category = true;
        s.waveform = VaWaveform::Triangle;
        s.strip_shape = Some(0.2);
        s.fw_osc_ctrl = on;
        s.lfo_dest = LfoDestination::OscCtrl;
        s.lfo_rate_hz = 20.0;
        s.lfo_amount = amount;
        render(s)
    };
    assert_eq!(shaped(false, 1.0), shaped(false, 0.0));
    assert_ne!(shaped(true, 1.0), shaped(true, 0.0));
    assert_eq!(shaped(true, 0.0), shaped(false, 0.0));
}

#[test]
fn waves_that_never_read_the_word_ignore_it() {
    let lfo = |set: fn(&mut SynthLayer), amount| {
        let mut s = SynthLayer::new(48_000.0);
        set(&mut s);
        s.fw_osc_ctrl = true;
        s.lfo_dest = LfoDestination::OscCtrl;
        s.lfo_rate_hz = 20.0;
        s.lfo_amount = amount;
        s.osc_env_amount = amount;
        render(s)
    };
    let pulse: fn(&mut SynthLayer) = |s| {
        s.waveform = VaWaveform::Pulse;
        s.pure_pulse_width = Some(0.5);
    };
    let wave: fn(&mut SynthLayer) = |s| {
        s.osc_mode = SynthOscMode::Wavetable;
        s.wavetable_index = 3;
        s.wavetable_position = 0.7;
    };
    let saw: fn(&mut SynthLayer) = |s| s.waveform = VaWaveform::Saw;
    for set in [pulse, wave, saw] {
        assert_eq!(lfo(set, 1.0), lfo(set, 0.0));
    }
    let sample: fn(&mut SynthLayer) = |s| s.osc_mode = SynthOscMode::Sample;
    assert_eq!(lfo(sample, 1.0), lfo(sample, 0.0));
}

#[test]
fn the_envelope_decay_has_no_floor_when_it_drives_osc_ctrl() {
    let level = |on| {
        let mut s = layer(FwStage::Sync2, on);
        s.osc_env_amount = 0.5;
        s.osc_env_attack_sec = 0.0005;
        s.osc_env_decay_sec = 0.01;
        s.note_on(48, 100);
        for _ in 0..48_000 {
            s.render_frame();
        }
        s.voices.iter().find(|v| v.active).map_or(0.0, |v| v.oenv)
    };
    assert!(level(true) < 0.01, "{}", level(true));
    assert!(level(false) < 0.01);
}

#[test]
fn the_control_words_reach_the_stage_unison_lanes() {
    // wave 1 of category 1 is a Sync stage: two lanes from Unison 1
    let t = type_of(1, 1).expect("Sync type");
    let render_at = |amount: f32, on: bool| {
        let mut s = layer(FwStage::Sync2, on);
        s.stage_unison_words = stage_unison(t);
        s.stage_unison = true;
        s.unison = 2;
        s.lfo_dest = LfoDestination::OscCtrl;
        s.lfo_amount = amount;
        assert!(s.stage_unison_words.is_some() && s.stage_words.is_none());
        render(s)
    };
    assert_eq!(render_at(1.0, false), render_at(0.0, false));
    assert_ne!(render_at(1.0, true), render_at(0.0, true));
}

#[test]
fn the_live_fm_dial_still_turns_with_the_switch() {
    let at = |amount: f32| {
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Fm;
        s.fw_osc_ctrl = true;
        // the panel's Osc Ctrl setter writes this field alone on an FM layer
        s.fm_amount = amount;
        render(s)
    };
    assert_ne!(at(0.1), at(0.9));
}

/// `|a| (1 - L)`: with the knob at 0, a negative amount opens the word at note-on and closes it as
/// the envelope rises. `a L` would stay clipped at 0 for the whole note.
#[test]
fn a_negative_envelope_amount_opens_at_note_on_and_closes_when_held() {
    let play = |amount: f32| {
        let mut s = layer(FwStage::ShapeSine, true);
        s.supersaw_detune = 0.0;
        s.fm_amount = 0.0;
        s.osc_env_amount = amount;
        s.osc_env_attack_sec = 0.02;
        s.osc_env_decay_sec = 45.0;
        render(s)
    };
    let (none, negative) = (play(0.0), play(-1.0));
    let apart = |r: std::ops::Range<usize>| {
        r.map(|i| (none[i] - negative[i]).abs())
            .fold(0.0_f32, f32::max)
    };
    assert!(apart(0..480) > 0.05, "{}", apart(0..480));
    assert!(apart(4_000..4_800) < apart(0..480) / 4.0);
}
