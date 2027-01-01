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
        assert!(
            up.record_key_up > 0.0,
            "the decay of the record goes with it"
        );
    }
}

/// Without the switch (`--legacy-piano-keyup`) the engine key-up stays under the note even when
/// the sound has a key-up record.
#[test]
fn the_engine_key_up_stays_below_the_note() {
    let (sound, _) = sound_with_key_up_record();
    let sound = Arc::new(sound);
    for velocity in [20u8, 64, 110] {
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(sound.clone()));
        piano.firmware_key_up = false;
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
        assert!(up.record_key_up == 0.0, "velocity {velocity}");
        assert!(
            (up.amp - 0.30 * note.amp).abs() < 1e-6,
            "velocity {velocity}: key-up {} against note {}",
            up.amp,
            note.amp
        );
    }
}

/// The default key-up is the record at the level of the note's meter: a note that has faded by
/// 20 dB gets a key-up about 20 dB lower.
#[test]
fn the_record_key_up_follows_the_faded_note() {
    let (mut sound, _) = sound_with_key_up_record();
    let tone = |i: usize| (std::f32::consts::TAU * 500.0 * i as f32 / 48_000.0).sin();
    // 10 dB per second.
    sound.strokes[0].pcm = (0..48_000 * 5)
        .map(|i| 0.5 * tone(i) * 10f32.powf(-(i as f32) / (48_000.0 * 2.0)))
        .collect();
    let sound = Arc::new(sound);
    let key_up_after = |frames: usize| {
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(sound.clone()));
        piano.note_on(60, 100);
        for _ in 0..frames {
            piano.render_frame();
        }
        piano.note_off(60);
        let up = piano.voices.iter().find(|v| v.is_release_sample);
        up.map(|v| (v.amp, v.record_key_up > 0.0))
            .expect("key-up voice")
    };
    let (early, record) = key_up_after(4_800);
    let (late, _) = key_up_after(48_000 * 2 + 4_800);
    assert!(record, "the record path is the default");
    let drop = 20.0 * (late / early).log10();
    assert!((drop + 20.0).abs() < 2.5, "{drop} dB for 20 dB of fade");
}

/// How the key is let go in [`release_over_held`].
#[derive(Debug, Clone, Copy)]
enum Lift {
    Key,
    Sustain,
    Sostenuto,
}

/// Plays note 60 for `held_s`, lets it go, and gives the loudest 20 ms of the next 140 ms over
/// the 20 ms before.
fn release_over_held(sound: &Arc<NpnoSound>, held_s: usize, lift: Lift, firmware: bool) -> f32 {
    let mut piano = PianoLayer::new(48_000.0);
    piano.set_sound(Some(sound.clone()));
    // The modelled pedal noise sounds at a lift by design; this measures the key-up.
    piano.pedal_noise_enabled = false;
    piano.firmware_key_up = firmware;
    let rms = |piano: &mut PianoLayer, frames: usize| {
        let sum: f32 = (0..frames).map(|_| piano.render_frame()[0].powi(2)).sum();
        (sum / frames as f32).sqrt()
    };
    piano.note_on(60, 100);
    match lift {
        Lift::Key => {}
        Lift::Sustain => {
            piano.set_damper_pedal(true, 127);
            piano.note_off(60);
        }
        Lift::Sostenuto => {
            piano.set_sostenuto_pedal(true, 127);
            piano.note_off(60);
        }
    }
    rms(&mut piano, held_s * 48_000 - 960);
    let held = rms(&mut piano, 960);
    assert!(held > 0.0, "the note still sounds");
    match lift {
        Lift::Key => piano.note_off(60),
        Lift::Sustain => piano.set_damper_pedal(false, 0),
        Lift::Sostenuto => piano.set_sostenuto_pedal(false, 0),
    }
    assert!(piano.voices.iter().any(|v| v.active && v.is_release_sample));
    (0..7).map(|_| rms(&mut piano, 960)).fold(0.0f32, f32::max) / held
}

/// Issue #1721: the key-up must not swell a note back, however it faded: by the loop decay
/// (`F+6`, in the envelope) or by the recorded decay of the sample itself.
#[test]
fn after_a_long_hold_the_key_up_does_not_swell() {
    // Different tones, so note and key-up add in power, as recorded strings and dampers do.
    let tone = |hz: f32, i: usize| (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin();
    let (mut looped, _) = sound_with_key_up_record();
    looped.strokes[0].pcm = (0..4_800).map(|i| 0.2 * tone(500.0, i)).collect();
    looped.strokes[1].pcm = (0..48_000).map(|i| 0.2 * tone(730.0, i)).collect();
    looped.strokes[0].loop_start = Some(100);
    looped.strokes[0].loop_end = Some(4_700);
    looped.strokes[0].loop_decay = -150;
    let (mut recorded, _) = sound_with_key_up_record();
    recorded.strokes[0].pcm = (0..48_000 * 17)
        .map(|i| 0.2 * tone(500.0, i) * (-(i as f32) / (48_000.0 * 3.0)).exp())
        .collect();
    recorded.strokes[1].pcm = looped.strokes[1].pcm.clone();
    for sound in [Arc::new(looped), Arc::new(recorded)] {
        for held_s in [1, 4, 8, 16] {
            for lift in [Lift::Key, Lift::Sustain, Lift::Sostenuto] {
                for firmware in [false, true] {
                    let rise = release_over_held(&sound, held_s, lift, firmware);
                    // 1.06 is +0.5 dB: the note's own release still sounds under the key-up.
                    assert!(
                        rise <= 1.06,
                        "{held_s} s {lift:?} {firmware}: release {rise} of held"
                    );
                }
            }
        }
    }
}
