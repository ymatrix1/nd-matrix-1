//! `SAMPLES` velocity layers: a played note uses the layer whose velocity range covers the key
//! velocity (audit G01). Only under `--legacy-sample-zone-select`: the firmware ignores velocity.

use super::test_util::{energy, render_n};
use super::*;
use std::sync::Arc;

fn zone(amplitude: f32, vel_low: u8, vel_high: u8) -> LoadedSynthSample {
    let pcm: Vec<f32> = (0..2048)
        .map(|i| amplitude * (i as f32 * 0.05).sin())
        .collect();
    LoadedSynthSample {
        root_key: 60,
        key_low: 0,
        key_high: 127,
        vel_low,
        vel_high,
        sample_rate: 48_000.0,
        pcm: pcm.into(),
        pcm_right: None,
        loop_start: Some(0),
        loop_end: Some(2048),
        loop_crossfade: 0,
        deemphasis: None,
        decay_loop: None,
        fast_start: None,
        stroke_gain: 1.0,
    }
}

fn layer() -> SynthLayer {
    // soft layer 1..=64 (quiet recording), loud layer 65..=127 (4 x the amplitude)
    let sound = SynthSampleSound::from_zones("Layered", vec![zone(0.1, 1, 64), zone(0.4, 65, 127)]);
    let mut s = SynthLayer::new(48_000.0);
    s.osc_mode = SynthOscMode::Sample;
    s.load_sample(Some(Arc::new(sound)));
    // `--legacy-sample-zone-select`
    s.sample_zone_fw = false;
    s
}

#[test]
fn by_default_the_velocity_does_not_choose_the_zone() {
    let mut s = layer();
    s.sample_zone_fw = true;
    for velocity in [30, 110] {
        s.note_on(60, velocity);
        let v = s.voices.iter().rfind(|v| v.active && v.gate).unwrap();
        assert_eq!(v.sample_zone_idx, Some(1), "the later record");
    }
    assert!(SynthLayer::new(48_000.0).sample_zone_fw);
}

#[test]
fn a_note_on_selects_the_velocity_layer() {
    let mut soft = layer();
    soft.note_on(60, 30);
    assert_eq!(soft.voices[0].sample_zone_idx, Some(0));
    let mut loud = layer();
    loud.note_on(60, 110);
    assert_eq!(loud.voices[0].sample_zone_idx, Some(1));
}

#[test]
fn the_loud_layer_plays_the_loud_recording() {
    // same note, velocities 64 and 65 straddle the layer edge: the level steps by the recording
    // gain ratio (4 x) times the (nearly equal) velocity gain
    let render = |vel: u8| {
        let mut s = layer();
        s.note_on(60, vel);
        energy(&render_n(&mut s, 4_800))
    };
    let (below, above) = (render(64), render(65));
    assert!(above > 8.0 * below, "layer edge: {below} -> {above}");
}
