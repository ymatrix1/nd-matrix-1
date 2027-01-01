//! The decay of the key-up (release) sample: the rate word `F17` of its own stroke record.
//!
//! VERIFIED (ARM runs of OS v1.66, `tools/arm_piano_keyup.py --scenario plain`): at note-off the
//! ARM writes the word of the key-up stroke's table (`npno_level/rate_table.rs`, indexed by the
//! sounding key as at note-on) to the voice it starts. Checked by
//! `tests::factory_key_up_rates_equal_the_arm_words`. The SMP runs it as any rate word, one
//! update per second interrupt (`slew_voice.rs`).
//!
//! Opt-in (`--firmware-piano-keyup-rate`). The default plays every sound with the word of one
//! Velvet Grand capture (`F17 = 0x3F7FF38E`): with the other parts of the release as they are,
//! some programs move further from the LLE with the stroke's word
//! (`docs/research/piano-release-slew-lle.md`).

use super::{npno_level::NpnoLevel, slew_voice, PianoLayer};

/// `2^23`, the unit of a rate word.
const Q23: f32 = 8_388_608.0;

impl PianoLayer {
    /// `F17` of the key-up voice of `record` for the sounding key `note`: the stroke's own word,
    /// or the constant with the switch off and for a record without a table.
    pub(super) fn key_up_f17(&self, model: Option<&NpnoLevel>, record: usize, note: u8) -> f32 {
        model
            .filter(|_| self.firmware_key_up_rate)
            .and_then(|m| m.rate_word_of(record, note))
            .filter(|&w| w != 0)
            .map_or_else(slew_voice::legacy_key_up_f17, |w| (w as f32 / Q23).min(1.0))
    }
}

/// Factor per output sample of a key-up voice whose rate word is `f17`.
pub(super) fn decay_per_sample(f17: f32, sample_rate: f32) -> f32 {
    (-1.0 / (sample_rate * slew_voice::key_up_tau_s(f17))).exp()
}

#[cfg(test)]
mod tests {
    use super::super::npno_level::{test_image, RECORDS, RECORD_LEN};
    use super::super::{NpnoSound, PianoSampleZone, PianoVoice};
    use super::*;
    use std::sync::Arc;

    /// `d = (1 - F17) * 2^24` the ARM wrote: `(sound, [(note, velocity, d)])`.
    type Runs = &'static [(u8, u8, u32)];
    const ARM: &[(&str, Runs)] = &[
        (
            "Piano/Digital/DX7 FullTines Lrg 6.0.npno",
            &[
                (36, 90, 2864),
                (60, 90, 3198),
                (67, 90, 3260),
                (84, 90, 3564),
            ],
        ),
        (
            "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno",
            &[
                (36, 90, 1420),
                (60, 20, 1594),
                (60, 90, 1594),
                (60, 127, 1594),
                (67, 90, 1638),
                (84, 90, 1768),
            ],
        ),
        (
            "Piano/Electric/EP5 BrightTines XL 6.1.npno",
            &[
                (36, 90, 472),
                (60, 90, 6460),
                (67, 90, 8296),
                (84, 90, 3530),
            ],
        ),
        (
            "Piano/Electric/EP8 Nefertiti XL 6.2.npno",
            &[
                (36, 90, 3242),
                (60, 90, 1600),
                (67, 90, 1638),
                (84, 90, 3564),
            ],
        ),
        (
            "Piano/Electric/Wurlitzer 1  6.3.npno",
            &[
                (36, 90, 2878),
                (60, 90, 3186),
                (67, 90, 3420),
                (84, 90, 3504),
            ],
        ),
        (
            "Piano/Grand/Silver Grand Med 6.1.npno",
            &[
                (36, 90, 1432),
                (60, 90, 3504),
                (67, 90, 3392),
                (84, 90, 1746),
            ],
        ),
        (
            "Piano/Grand/Velvet Grand Med 6.1.npno",
            &[
                (36, 90, 2864),
                (60, 20, 3186),
                (60, 90, 3186),
                (60, 127, 3186),
                (67, 90, 3272),
                (84, 90, 3504),
            ],
        ),
        (
            "Piano/Upright/Felt Upright Lrg 6.2.npno",
            &[
                (36, 90, 2838),
                (60, 90, 3894),
                (67, 90, 3260),
                (84, 90, 3504),
            ],
        ),
        (
            "Piano/Upright/Pearl Upright Lrg 6.0.npno",
            &[
                (36, 90, 2838),
                (60, 90, 3186),
                (67, 90, 3260),
                (84, 90, 3504),
            ],
        ),
    ];

    #[test]
    fn a_smaller_decay_word_lasts_longer_and_the_legacy_word_is_243_ms() {
        let legacy = slew_voice::legacy_key_up_f17();
        assert!((slew_voice::key_up_tau_s(legacy) - 0.2426).abs() < 1e-3);
        let slow = (Q23 - 797.0) / Q23;
        assert!(
            (slew_voice::key_up_tau_s(slow) / slew_voice::key_up_tau_s(legacy) - 2.0).abs() < 0.01
        );
        assert!(decay_per_sample(slow, 48_000.0) > decay_per_sample(legacy, 48_000.0));
    }

    #[test]
    fn without_a_level_model_or_with_the_switch_off_the_word_is_the_constant() {
        let mut piano = PianoLayer::new(48_000.0);
        let legacy = slew_voice::legacy_key_up_f17();
        assert_eq!(piano.key_up_f17(None, 0, 60), legacy);
        piano.firmware_key_up_rate = true;
        assert_eq!(piano.key_up_f17(None, 0, 60), legacy);
    }

    /// Key-up stroke decay words of the synthetic sound, by entry: all unlike the constant's.
    fn entry_word(entry: u32) -> u32 {
        0x80_0000 - 100 * (entry + 1)
    }

    /// Note 60 on root 60 with a note stroke and a key-up stroke whose table holds
    /// [`entry_word`]; no vendor data.
    fn sound_with_key_up_rates() -> NpnoSound {
        let mut image = test_image(60, &[(0, 0, 0), (2, -5, 0)], 0);
        for record in 0..2 {
            for entry in 0..14 {
                let at = RECORDS + RECORD_LEN * record + 0x36 + 4 * entry;
                image[at..at + 4].copy_from_slice(&entry_word(entry as u32).to_be_bytes());
            }
        }
        let model = NpnoLevel::parse(&image).expect("level model");
        let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 4800], 48_000.0);
        sound.strokes = vec![sound.strokes[0].clone(); 2];
        // a release zone, so that the engine starts a key-up voice at all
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
        sound.firmware_level = Some(Arc::new(model));
        sound
    }

    /// The key-up voice after a note of `sound_with_key_up_rates`.
    fn key_up_voice(sound: &Arc<NpnoSound>, switch: bool, slew: bool) -> PianoVoice {
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(sound.clone()));
        piano.firmware_key_up_rate = switch;
        piano.firmware_slew = slew;
        piano.note_on(60, 100);
        piano.note_off(60);
        *piano
            .voices
            .iter()
            .find(|v| v.active && v.is_release_sample)
            .expect("key-up voice")
    }

    /// Note 60 on root 60 reads entry 1.
    fn stroke_f17() -> f32 {
        entry_word(1) as f32 / Q23
    }

    #[test]
    fn the_switch_gives_the_word_of_the_stroke() {
        let sound = sound_with_key_up_rates();
        let model = sound.firmware_level.as_deref();
        let mut piano = PianoLayer::new(48_000.0);
        assert_eq!(
            piano.key_up_f17(model, 1, 60),
            slew_voice::legacy_key_up_f17()
        );
        piano.firmware_key_up_rate = true;
        assert_eq!(piano.key_up_f17(model, 1, 60), stroke_f17());
        assert_ne!(stroke_f17(), slew_voice::legacy_key_up_f17());
    }

    #[test]
    fn the_engine_key_up_voice_decays_by_the_stroke_word_under_the_switch() {
        let sound = Arc::new(sound_with_key_up_rates());
        for (switch, f17) in [
            (false, slew_voice::legacy_key_up_f17()),
            (true, stroke_f17()),
        ] {
            let voice = key_up_voice(&sound, switch, false);
            assert!(!voice.slew.is_active());
            assert_eq!(
                voice.record_key_up,
                decay_per_sample(f17, 48_000.0),
                "{switch}"
            );
        }
    }

    #[test]
    fn the_slewed_key_up_voice_runs_the_stroke_word_under_the_switch() {
        let sound = Arc::new(sound_with_key_up_rates());
        let fall = |switch| {
            let mut slew = key_up_voice(&sound, switch, true).slew;
            assert!(slew.is_active());
            let first = slew.tick().0;
            let mut last = first;
            for _ in 0..4_800 {
                last = slew.tick().0;
            }
            last / first
        };
        // 0.1 s: exp(-0.1 / tau), tau 1.9 s for the stroke's word and 0.24 s for the constant
        for (switch, f17) in [
            (false, slew_voice::legacy_key_up_f17()),
            (true, stroke_f17()),
        ] {
            let want = (-0.1 / slew_voice::key_up_tau_s(f17)).exp();
            assert!(
                (fall(switch) - want).abs() < 0.01,
                "{switch}: {}",
                fall(switch)
            );
        }
    }

    /// Returns early without the factory bank (D20).
    #[test]
    fn factory_key_up_rates_equal_the_arm_words() {
        let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
            return;
        };
        for &(name, runs) in ARM {
            let m = NpnoLevel::parse(&archive.read_entry(&mut file, name).unwrap()).unwrap();
            for &(note, velocity, d) in runs {
                let touch = crate::piano::touch_curve::TouchCurve::Medium;
                let (record, _) = m.key_up(note, velocity, touch, false, false).unwrap();
                let word = m.rate_word_of(usize::from(record), note).unwrap();
                assert_eq!(2 * (0x80_0000 - word), d, "{name} {note} {velocity}");
            }
        }
    }
}
