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
    use super::*;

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
