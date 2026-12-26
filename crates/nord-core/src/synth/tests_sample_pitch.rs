//! `sample_pitch_fw`: the note-to-step ratio of the `SAMPLES` oscillator (opt-in firmware join of
//! the zone word and the firmware table entry, `sinc::step_join`).

use super::*;
use std::sync::Arc;

fn step(fw: bool, note: u8) -> f64 {
    let pcm: Vec<f32> = (0..512).map(|i| (i as f32 / 32.0).sin()).collect();
    let sound = Arc::new(SynthSampleSound::new_synthetic(
        "PitchLaw",
        60,
        &pcm,
        48_000.0,
        Some((128, 384)),
        16,
    ));
    let mut s = SynthLayer::new(48_000.0);
    s.osc_mode = SynthOscMode::Sample;
    s.sample_pitch_fw = fw;
    s.load_sample(Some(sound));
    s.note_on(note, 100);
    s.voices[0].sample_step
}

#[test]
fn firmware_pitch_law_is_off_by_default_and_near_native_at_the_root_key() {
    assert!(!SynthLayer::new(48_000.0).sample_pitch_fw);
    assert!((step(false, 36) - 0.25).abs() < 1e-12);
    // One Q8 tune count (0.23 %) plus the 11-bit entry rounding bound the root-key error.
    assert!((step(true, 60) - 1.0).abs() < 3e-3, "{}", step(true, 60));
}

#[test]
fn firmware_pitch_law_follows_the_semitone_law_within_half_a_percent() {
    for note in [24u8, 36, 60, 72, 96] {
        let (eq, fw) = (step(false, note), step(true, note));
        assert!(
            eq != fw && (fw / eq - 1.0).abs() < 5e-3,
            "{note}: {eq} {fw}"
        );
    }
}

#[test]
fn firmware_step_equals_the_step_join_of_the_zone() {
    let want = crate::sinc::step_join::output_step(48, 60, 48_000.0, 48_000.0);
    assert!((step(true, 48) - want).abs() < 1e-12);
}

fn step_at_octave(fw: bool, note: u8, octave: i8) -> f64 {
    let pcm: Vec<f32> = (0..512).map(|i| (i as f32 / 32.0).sin()).collect();
    let sound = Arc::new(SynthSampleSound::new_synthetic(
        "Octave", 60, &pcm, 48_000.0, None, 16,
    ));
    let mut s = SynthLayer::new(48_000.0);
    s.osc_mode = SynthOscMode::Sample;
    s.sample_pitch_fw = fw;
    s.octave_offset = octave;
    s.load_sample(Some(sound));
    s.note_on(note, 100);
    s.voices[0].sample_step
}

#[test]
fn octave_offset_scales_the_sample_step_by_two_per_octave() {
    let base = step_at_octave(false, 60, 0);
    for oct in [-3i8, -1, 1, 2, 3] {
        let got = step_at_octave(false, 60, oct);
        let want = base * 2.0f64.powi(i32::from(oct));
        assert!(
            (got / want - 1.0).abs() < 1e-9,
            "oct {oct}: {got} vs {want}"
        );
    }
}

#[test]
fn firmware_law_takes_the_entry_of_the_key_with_the_octave() {
    // one zone rooted at 60: the step of key 36 an octave down is that of key 24, rounding of
    // the low entry included, not half that of key 36
    for (note, oct) in [(36u8, -1i8), (60, 1), (84, -2)] {
        let shifted = i32::from(note) + 12 * i32::from(oct);
        let want = crate::sinc::step_join::output_step(shifted, 60, 48_000.0, 48_000.0);
        let got = step_at_octave(true, note, oct);
        assert!((got - want).abs() < 1e-12, "{note} {oct}: {got} vs {want}");
    }
}

/// The root key of the zone a new voice plays, on three zones an octave apart.
fn zone_root_at_octave(fw: bool, zone_octave: bool, note: u8, octave: i8) -> (u8, f64) {
    let pcm: Vec<f32> = (0..512).map(|i| (i as f32 / 32.0).sin()).collect();
    let mut sound = SynthSampleSound::new_synthetic("Zones", 60, &pcm, 48_000.0, None, 0);
    let zone = sound.zones[0].clone();
    sound.zones = [(48, 0, 53), (60, 54, 65), (72, 66, 127)]
        .into_iter()
        .map(|(root_key, key_low, key_high)| {
            let mut z = zone.clone();
            (z.root_key, z.key_low, z.key_high) = (root_key, key_low, key_high);
            z
        })
        .collect();
    let mut s = SynthLayer::new(48_000.0);
    s.osc_mode = SynthOscMode::Sample;
    (s.sample_pitch_fw, s.sample_zone_octave) = (fw, zone_octave);
    s.octave_offset = octave;
    s.load_sample(Some(Arc::new(sound)));
    s.note_on(note, 100);
    let step = s.voices[0].sample_step;
    (s.sample_voice_steps()[0].root_key, step)
}

#[test]
fn the_layer_octave_picks_the_zone_by_default_as_the_arm_does() {
    for oct in [-1i8, 0, 1] {
        let want = (60 + 12 * i16::from(oct)) as u8;
        for fw in [false, true] {
            assert_eq!(zone_root_at_octave(fw, true, 60, oct).0, want, "{fw} {oct}");
        }
        // the legacy choice: the struck key
        assert_eq!(
            zone_root_at_octave(false, false, 60, oct).0,
            60,
            "oct {oct}"
        );
    }
    // the shifted key stays a MIDI key
    assert_eq!(zone_root_at_octave(true, true, 126, 2).0, 72);
    assert_eq!(zone_root_at_octave(true, true, 1, -2).0, 48);
}

#[test]
fn the_shifted_zone_keeps_the_sounding_pitch() {
    for oct in [-1i8, 1] {
        let (old_root, old) = zone_root_at_octave(false, false, 60, oct);
        let (new_root, new) = zone_root_at_octave(false, true, 60, oct);
        assert_ne!(old_root, new_root);
        // pitch = zone root + 12 log2(step)
        let pitch = |root: u8, step: f64| f64::from(root) + 12.0 * step.log2();
        assert!(
            (pitch(old_root, old) - pitch(new_root, new)).abs() < 1e-9,
            "{oct}"
        );
    }
}

#[test]
fn fine_and_coarse_tune_move_the_sample_step_g28() {
    let pcm: Vec<f32> = (0..512).map(|i| (i as f32 / 32.0).sin()).collect();
    let step = |cents: f32| {
        let sound = Arc::new(SynthSampleSound::new_synthetic(
            "Tune", 60, &pcm, 48_000.0, None, 0,
        ));
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Sample;
        s.pitch_cents = cents;
        s.load_sample(Some(sound));
        s.note_on(60, 100);
        s.voices[0].sample_step
    };
    assert!(
        (step(1200.0) / step(0.0) - 2.0).abs() < 1e-9,
        "+12 semitones"
    );
    assert!((step(-50.0) / step(0.0) - 2f64.powf(-50.0 / 1200.0)).abs() < 1e-6);
}

#[test]
fn whole_semitones_of_the_tune_go_into_the_table_key_with_the_firmware_law() {
    let pcm: Vec<f32> = (0..512).map(|i| (i as f32 / 32.0).sin()).collect();
    let step = |fw: bool, note: u8, octave: i8, cents: f32| {
        let sound = Arc::new(SynthSampleSound::new_synthetic(
            "Tune", 60, &pcm, 48_000.0, None, 0,
        ));
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Sample;
        s.sample_pitch_fw = fw;
        (s.octave_offset, s.pitch_cents) = (octave, cents);
        s.load_sample(Some(sound));
        s.note_on(note, 100);
        s.voices[0].sample_step
    };
    // an octave down and twelve semitones up is the struck key, bit for bit, at keys whose low
    // entry rounds differently from half the entry an octave above
    for note in [28u8, 36, 43] {
        assert_eq!(
            step(true, note, -1, 1200.0),
            step(true, note, 0, 0.0),
            "{note}"
        );
        assert_eq!(
            step(true, note, 1, -1200.0),
            step(true, note, 0, 0.0),
            "{note}"
        );
    }
    let key = |k: i32| crate::sinc::step_join::output_step(k, 60, 48_000.0, 48_000.0);
    assert!((step(true, 60, 0, 700.0) - key(67)).abs() < 1e-12);
    // the entry takes the nearest semitone and the rest stays a ratio: the split of the stored
    // coarse and fine fields, whichever their signs
    for (cents, semis, fine) in [(670.0, 67, -30.0), (-470.0, 55, 30.0), (730.0, 67, 30.0)] {
        let want = key(semis) * 2f64.powf(fine / 1200.0);
        assert!((step(true, 60, 0, cents) - want).abs() < 1e-7, "{cents}");
    }
}
