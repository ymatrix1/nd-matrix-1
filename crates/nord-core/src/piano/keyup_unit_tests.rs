//! The unit of the key-up amplitude under `firmware_key_up` (`--piano-keyup-fw`, D226, D1107).

use super::extra_voice::Q23_ONE;
use super::npno_level::{test_image, NpnoLevel};
use super::{NpnoSound, PianoLayer, PianoSampleZone};
use std::sync::Arc;

/// A sound with a level model plays the note and its key-up sample in the same unit, the level
/// word (`level_q23 / 2^23`); this test proves only that code path. VERIFIED apart from it: the
/// firmware multiplies both words by the same hold gain (`smp-slew.md` s6, the key-up record's
/// `F19` and `F-2` in `tools/arm_smp_slew_init.py capture`), so their ratio is the firmware's
/// whatever the sample scale is.
/// A sound with a level model, a key-up record and the release zone that starts a key-up voice.
fn sound_with_key_up_record() -> (NpnoSound, NpnoLevel) {
    let image = test_image(60, &[(0, 0, 0), (2, -5, 0)], 0);
    let model = NpnoLevel::parse(&image).expect("level model");
    let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 4800], 48_000.0);
    let stroke = sound.strokes[0].clone();
    sound.strokes = vec![stroke; 2];
    // A release zone, so that the engine starts a key-up voice at all.
    sound.zones.push(PianoSampleZone {
        key_low: 0,
        key_high: 127,
        vel_low: 1,
        vel_high: 127,
        root_key: 60,
        tune_cents: 0,
        trigger_release: true,
        damper_down: false,
        stroke_idx: 1,
    });
    sound.firmware_level = Some(Arc::new(model.clone()));
    (sound, model)
}

#[test]
fn the_key_up_amplitude_is_the_record_level_word() {
    let (sound, model) = sound_with_key_up_record();
    for velocity in [20u8, 64, 110] {
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(Arc::new(sound.clone())));
        piano.firmware_key_up = true;
        piano.note_on(60, velocity);
        piano.note_off(60);
        let touch = piano.touch_curve_for(60);
        let res = piano.struck_string_res(60);
        let (_, want) = model
            .key_up(60, velocity, touch, false, res)
            .expect("key-up record");
        let up = piano
            .voices
            .iter()
            .find(|v| v.active && v.is_release_sample)
            .expect("key-up voice");
        let note = piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample)
            .expect("note voice");
        let got = up.amp;
        assert!(
            (got - want as f32 / Q23_ONE).abs() < 1e-6,
            "velocity {velocity}: {got} against {want} (note {})",
            note.amp
        );
        assert_eq!(up.gain, note.gain, "no other factor on the key-up");
        assert!(up.record_key_up, "the 0.24 s decay goes with the record");
    }
}

/// Issue #1721: the record level is the same however far the note has faded, so a held note swells
/// back at key-up, which recordings of the instrument do not do. It is opt-in (`--piano-keyup-fw`);
/// by default the key-up stays under the note even when the sound has a key-up record.
#[test]
fn by_default_the_key_up_stays_below_the_note() {
    let (sound, _) = sound_with_key_up_record();
    let sound = Arc::new(sound);
    for velocity in [20u8, 64, 110] {
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(sound.clone()));
        piano.note_on(60, velocity);
        piano.note_off(60);
        let note = piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample)
            .expect("note voice");
        let up = piano
            .voices
            .iter()
            .find(|v| v.active && v.is_release_sample)
            .expect("key-up voice");
        assert!(!up.record_key_up, "velocity {velocity}");
        assert!(
            (up.amp - 0.30 * note.amp).abs() < 1e-6,
            "velocity {velocity}: key-up {} against note {}",
            up.amp,
            note.amp
        );
    }
}

/// Issue #1721: a note held until it has faded must not swell back at key-up. The looped stroke
/// decays while held (`F+6`), so after 4 s the note is far below its strike.
#[test]
fn after_a_long_hold_the_key_up_does_not_swell() {
    let (mut sound, _) = sound_with_key_up_record();
    sound.strokes[0].loop_start = Some(100);
    sound.strokes[0].loop_end = Some(4_700);
    sound.strokes[0].loop_decay = -500;
    let mut piano = PianoLayer::new(48_000.0);
    piano.set_sound(Some(Arc::new(sound)));
    piano.note_on(60, 100);
    let rms = |piano: &mut PianoLayer, frames: usize| {
        let sum: f32 = (0..frames).map(|_| piano.render_frame()[0].powi(2)).sum();
        (sum / frames as f32).sqrt()
    };
    rms(&mut piano, 4 * 48_000);
    let held = rms(&mut piano, 960);
    assert!(held > 0.0, "the note still sounds");
    piano.note_off(60);
    let released = rms(&mut piano, 960);
    assert!(
        released < 1.35 * held,
        "release {released} against held {held}"
    );
}
