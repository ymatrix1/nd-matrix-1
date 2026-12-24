//! Soft Release under the sustain pedal, against the ARM behaviour of
//! `docs/research/piano-soft-release-pedal.md`: a pedal lift releases as a key release does, and
//! the half pedal's damping does not depend on the switch.

use super::npno_level::{set_facts, test_image, NpnoLevel};
use super::{NpnoSound, PianoLayer};
use std::sync::Arc;

/// Exponential sound of class 5 with release codes 46 / 52 (Soft Release doubles the time).
fn layer(soft: bool) -> PianoLayer {
    let mut image = test_image(60, &[(0, 0, 0)], 0);
    set_facts(&mut image, 0x0464, 1, 0);
    image[0x44] = 5;
    image[0x75E + 0x72..0x75E + 0x74].copy_from_slice(&[46, 52]);
    let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 96_000], 48_000.0);
    sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
    let mut piano = PianoLayer::new(48_000.0);
    piano.set_sound(Some(Arc::new(sound)));
    piano.firmware_soft_release = true;
    piano.soft_release = soft;
    piano
}

/// Envelope 100 ms after the release that `release` performs on a held note 60.
fn env_after(piano: &mut PianoLayer, release: impl Fn(&mut PianoLayer)) -> f32 {
    piano.note_on(60, 100);
    release(piano);
    for _ in 0..4_800 {
        piano.render_frame();
    }
    piano
        .voices
        .iter()
        .find(|v| v.active && !v.is_release_sample)
        .map_or(0.0, |v| v.env)
}

fn pedal_lift(piano: &mut PianoLayer) {
    piano.set_damper_pedal(true, 100);
    piano.note_off(60);
    piano.set_damper_pedal(false, 100);
}

#[test]
fn a_pedal_lift_releases_like_a_key_release() {
    for soft in [false, true] {
        let key = env_after(&mut layer(soft), |p| p.note_off(60));
        let lift = env_after(&mut layer(soft), pedal_lift);
        assert!((key - lift).abs() < 1e-6, "soft {soft}: {key} vs {lift}");
    }
    let plain = env_after(&mut layer(false), pedal_lift);
    let soft = env_after(&mut layer(true), pedal_lift);
    assert!(soft > plain, "{soft} {plain}");
}

/// ARM scenario `c`: the pedal goes down and up while the key is held, then the key is released.
#[test]
fn a_key_release_after_the_lift_is_a_plain_release() {
    let after_lift = |p: &mut PianoLayer| {
        p.set_damper_pedal(true, 100);
        p.set_damper_pedal(false, 100);
        p.note_off(60);
    };
    for soft in [false, true] {
        let key = env_after(&mut layer(soft), |p| p.note_off(60));
        let got = env_after(&mut layer(soft), after_lift);
        assert!((key - got).abs() < 1e-6, "soft {soft}: {key} vs {got}");
    }
}

#[test]
fn the_half_pedal_damping_ignores_the_switch() {
    let half = |p: &mut PianoLayer| {
        p.damper_half = true;
        p.note_off(60);
    };
    let off = env_after(&mut layer(false), half);
    let on = env_after(&mut layer(true), half);
    assert!(off > 0.0 && (off - on).abs() < 1e-6, "{off} {on}");
}
