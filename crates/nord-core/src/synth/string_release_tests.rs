//! Tests of `string_release.rs`. The expected numbers are the words read from the running DSP
//! (derived values, `tools/sty_string_release.py lle`); the sample curves are the Spitfire String
//! Quintet's nine bytes.

use super::*;
use crate::synth::test_util::render_n;
use crate::synth::{SynthLayer, SynthSampleSound};
use std::sync::Arc;

const QUINTET: StringRelease = StringRelease {
    level: [57, 68, 91],
    rate: [39, 34, 32],
    release: [53, 49, 43],
};

#[test]
fn targets_match_the_run_over_keys_and_knobs() {
    // (key, knob, DSP target word)
    for (key, knob, word) in [
        (60u8, 0u8, 0.096_091_14f32),
        (60, 53, 0.096_091_14),
        (60, 62, 0.096_091_14),
        (60, 66, 0.113_167_73),
        (60, 70, 0.285_998_05),
        (60, 75, 0.694_859_2),
        (60, 100, 1.0),
        (36, 53, 0.052_141_29),
        (48, 53, 0.068_973_08),
        (76, 53, 0.212_850_66),
        (96, 53, 0.314_219_06),
    ] {
        let v = VoiceStringRelease::new(&QUINTET, key, 48_000.0);
        let p = v.plan.unwrap();
        let got = target(p.a, p.offset, knob);
        let db = 20.0 * (got / word).log10();
        assert!(db.abs() < 0.013, "key {key} knob {knob}: {got} vs {word}");
    }
}

#[test]
fn the_drop_follows_the_dsp_pass_rate_at_any_host_rate() {
    // Key 60: `c = 0.998531` per pass; after 723 passes the DSP gain was 0.408 344.
    let seconds = 723.0 * FRAMES_PER_PASS / FIRMWARE_FRAME_RATE_HZ as f32;
    for rate in [44_100.0f32, 48_000.0, 96_000.0] {
        let mut v = VoiceStringRelease::new(&QUINTET, 60, rate);
        let mut g = 1.0;
        for _ in 0..(seconds * rate).round() as usize {
            g = v.advance(false, 53);
        }
        assert!((g - 0.408_344).abs() < 2e-3, "{rate}: {g}");
    }
}

#[test]
fn a_held_gate_keeps_unity_and_an_idle_voice_is_untouched() {
    let mut v = VoiceStringRelease::new(&QUINTET, 60, 48_000.0);
    assert!((0..1000).all(|_| v.advance(true, 53) == 1.0));
    let after = v.advance(false, 53);
    assert!(after < 1.0);
    assert_eq!(v.advance(true, 53), 1.0, "a new gate starts over");
    let mut idle = VoiceStringRelease::default();
    assert!((0..1000).all(|_| idle.advance(false, 0) == 1.0));
}

#[test]
fn a_longer_release_knob_retargets_a_sounding_tail() {
    let mut v = VoiceStringRelease::new(&QUINTET, 60, 48_000.0);
    let mut low = 1.0;
    for _ in 0..48_000 {
        low = v.advance(false, 53);
    }
    let high = v.advance(false, 100);
    assert!(high > low, "{high} vs {low}");
}

fn layer(release: Option<StringRelease>) -> SynthLayer {
    let pcm: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    let mut sound = SynthSampleSound::new_synthetic("s", 60, &pcm, 48_000.0, None, 0);
    sound.style = crate::cbin::SampleStyle::parse(&[0; 92]).map(|mut s| {
        s.string_release = release;
        s
    });
    let mut s = SynthLayer::new(48_000.0);
    s.load_sample_preset(Some(Arc::new(sound)));
    s.osc_mode = SynthOscMode::Sample;
    s.release_sec = 0.683;
    s
}

/// Output of a note held 0.1 s and released for 0.2 s.
fn note(mut s: SynthLayer) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
    s.note_on(60, 100);
    let held = render_n(&mut s, 4800);
    s.note_off(60);
    (held, render_n(&mut s, 9600))
}

#[test]
fn the_switch_drops_only_the_released_tail_of_a_string_sample() {
    let energy = |x: &[[f32; 2]]| x[4800..].iter().map(|[l, r]| l * l + r * r).sum::<f32>();
    let plain = note(layer(Some(QUINTET)));
    let mut on = layer(Some(QUINTET));
    on.sample_string_release = true;
    let special = note(on);
    assert_eq!(plain.0, special.0, "held part is untouched");
    assert!(energy(&plain.1) > 0.0);
    assert!(energy(&special.1) < 0.1 * energy(&plain.1));
    // no block in the sample: the switch changes nothing
    let mut without = layer(None);
    without.sample_string_release = true;
    assert_eq!(note(without), note(layer(None)));
}

#[test]
fn the_knob_comes_from_the_release_time() {
    let mut s = SynthLayer::new(48_000.0);
    for (sec, knob) in [(0.683, 53), (0.0, 0), (1000.0, 127)] {
        s.release_sec = sec;
        assert_eq!(s.string_release_knob(), knob, "{sec}");
    }
}

#[test]
fn the_memoised_knob_follows_every_input() {
    use crate::synth::{EnvKnobs, StripKnobs};
    let knobs = EnvKnobs {
        attack: 0,
        decay: 127,
        release: 40,
    };
    let mut s = SynthLayer::new(48_000.0);
    let check = |s: &mut SynthLayer| {
        let want = s.string_release_knob();
        assert_eq!(s.string_release_knob_memo(), want);
        assert_eq!(s.release_knob_memo.map(|(_, k)| k), Some(want));
        want
    };
    s.release_sec = 0.683;
    assert_eq!(check(&mut s), 53);
    s.strip_knobs = Some(StripKnobs {
        amp: knobs,
        filter: knobs,
    });
    assert_eq!(check(&mut s), 40);
    s.mark_envelopes_loaded();
    assert_eq!(check(&mut s), 40);
    s.release_sec = 45.0;
    assert_eq!(check(&mut s), 127, "an edited release moves the knob");
    s.mark_envelopes_loaded();
    assert_eq!(check(&mut s), 40, "a load takes the stored knob again");
    s.knob_laws = false;
    assert_eq!(check(&mut s), 127);
}
