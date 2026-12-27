//! The stroke position of the Soft timbre on acoustic pianos (timbre mode `0x19`), part of the
//! `--firmware-piano-timbre` opt-in.
//!
//! The voice frame builder `0xC00AA520` adds a per-mode word to the velocity position `T` the
//! stroke selector reads (`[voice + 0x24]`), so a mode with a word picks a softer recorded
//! stroke. The level index `X` (`[voice + 0x28]`) keeps the unraised `T`.
//! `docs/research/piano-timbre-gain.md` s10.

use super::PianoLayer;

/// The one mode with a non-zero word: Soft on the grand and upright classes (5 and 6).
pub const SOFT_ACOUSTIC_MODE: u8 = 0x19;

/// VERIFIED: the word of mode `0x19` in the table at `0xC02A1D5C` (OS v1.66; the words of the
/// other ten modes `0x10..=0x1A` are 0), read by `tools/arm_piano_soft_stroke.py`, which also
/// shows the positions the firmware then holds (5 of 5 velocities with a word to apply).
pub const SOFT_ACOUSTIC_WORD: u8 = 40;

/// VERIFIED: `cmp lr, #0xC8` / `movge lr, #0xC8` (ARM `0xC00AA794..0xC00AA79C`).
/// Checked by `tests::the_raised_position_limit_is_the_compare_of_the_arm`.
const RAISED_MAX: u16 = 200;

/// The position `T` raised by the mode word: `min(200, T + max(0, word - T / 2))`, unchanged for
/// word 0.
pub fn raised_position(t: u16, word: u8) -> u16 {
    if word == 0 {
        return t;
    }
    (t + u16::from(word).saturating_sub(t >> 1)).min(RAISED_MAX)
}

impl PianoLayer {
    /// The position word of the next strike (0 unless the firmware timbre gives it one).
    pub(super) fn timbre_position_word(&self) -> u8 {
        if self.firmware_timbre_mode() == Some(SOFT_ACOUSTIC_MODE) {
            SOFT_ACOUSTIC_WORD
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::npno_level::{test_image, NpnoLevel};
    use super::super::touch_curve::TouchCurve;
    use super::super::{NpnoSound, PianoTimbre};
    use super::*;
    use std::sync::Arc;

    /// `(velocity position, position the ARM held under mode 0x19)`, Velvet Grand note 60.
    const ARM: [(u16, u16); 6] = [
        (200, 200),
        (137, 137),
        (78, 79),
        (54, 67),
        (27, 54),
        (0, 40),
    ];

    #[test]
    fn matches_the_positions_the_firmware_held() {
        for (t, raised) in ARM {
            assert_eq!(raised_position(t, SOFT_ACOUSTIC_WORD), raised, "T {t}");
            assert_eq!(raised_position(t, 0), t);
        }
    }

    #[test]
    fn only_the_firmware_soft_timbre_of_a_grand_or_upright_raises() {
        let layer = |class: u8| {
            let mut image = test_image(60, &[(0, 0, 0)], 0);
            image[0x44] = class;
            let mut sound = NpnoSound::new_synthetic("fw", 60, &[0.1; 64], 48_000.0);
            sound.firmware_level = Some(Arc::new(NpnoLevel::parse(&image).unwrap()));
            let mut layer = PianoLayer::new(48_000.0);
            layer.set_sound(Some(Arc::new(sound)));
            layer.timbre = PianoTimbre::Soft;
            layer
        };
        for class in [5, 6] {
            let mut l = layer(class);
            assert_eq!(l.timbre_position_word(), 0, "opt-in");
            l.firmware_timbre_gain = true;
            assert_eq!(l.level_x_law().position_word, SOFT_ACOUSTIC_WORD);
            l.timbre = PianoTimbre::Mid;
            assert_eq!(l.timbre_position_word(), 0);
        }
        let mut electric = layer(2);
        electric.firmware_timbre_gain = true;
        assert_eq!(electric.timbre_position_word(), 0);
    }

    #[test]
    fn a_raised_strike_takes_the_softer_stroke_at_the_same_level_index() {
        // Thresholds 0, 30, 50: velocity 100 is position 27 (stroke 0), raised 54 (stroke 2).
        let image = test_image(60, &[(0, 10, 0), (0, 20, 30), (0, 30, 50)], 0);
        let model = NpnoLevel::parse(&image).unwrap();
        assert_eq!(TouchCurve::Medium.velocity_position(100), 27);
        let law = super::super::npno_level::XLaw {
            position_word: SOFT_ACOUSTIC_WORD,
            ..Default::default()
        };
        let plain = model.voices_dyn(60, 100, TouchCurve::Medium, true, 0);
        let soft = model.voices_dyn(60, 100, TouchCurve::Medium, true, law);
        assert_eq!(plain.last().unwrap().record, 0);
        assert_eq!(soft.last().unwrap().record, 2);
        // Level law: the record's offset changes, the X of the velocity does not.
        let x = |offset| {
            super::super::velocity_level::amplitude_q23(offset, TouchCurve::Medium.x(100), 0)
        };
        assert_eq!(plain.last().unwrap().amplitude_q23, x(10));
        assert_eq!(soft.last().unwrap().amplitude_q23, x(30));
    }

    /// VERIFIED: the two level calls (extra voice, main voice) of the ARM run at note 60 with
    /// mode 0 and mode `0x19` forced (`tools/arm_piano_soft_stroke.py`). Returns early without
    /// the factory backup (D20).
    #[test]
    fn velvet_grand_levels_equal_the_arm() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        let bytes = archive
            .read_entry(&mut file, "Piano/Grand/Velvet Grand Med 6.1.npno")
            .unwrap();
        let model = NpnoLevel::parse(&bytes).unwrap();
        let soft = super::super::npno_level::XLaw {
            position_word: SOFT_ACOUSTIC_WORD,
            ..Default::default()
        };
        for (velocity, plain, raised) in [
            (64, [1_890_059, 1_890_059], [1_890_059, 1_890_059]),
            (80, [2_436_986, 2_408_995], [2_735_424, 2_735_424]),
            (100, [3_780_118, 3_736_700], [4_146_128, 4_098_506]),
            (127, [5_729_588, 5_534_417], [6_972_929, 7_053_950]),
        ] {
            for (law, want) in [(Default::default(), plain), (soft, raised)] {
                let got: Vec<u32> = model
                    .voices_dyn(60, velocity, TouchCurve::Medium, true, law)
                    .iter()
                    .map(|v| v.amplitude_q23)
                    .collect();
                assert_eq!(got, want, "velocity {velocity} {law:?}");
            }
        }
    }

    /// `cmp lr, #200` and `movge lr, #200` at `0xC00AA794`. Skips without the v1.66 update file.
    #[test]
    fn the_raised_position_limit_is_the_compare_of_the_arm() {
        use crate::dsp_image::test_matrix::{arm_word, with_v166_code};
        with_v166_code(|code| {
            assert_eq!(
                arm_word(code, 0xC00A_A794),
                0xE35E_0000 | u32::from(RAISED_MAX)
            );
            assert_eq!(
                arm_word(code, 0xC00A_A79C),
                0xA3A0_E000 | u32::from(RAISED_MAX)
            );
        });
    }

    /// The word of each mode `0x10..=0x1A` at ARM `0xC02A1D5C` and the cap of `cmp` / `movge`
    /// (`0xC00AA794`, `0xC00AA79C`). Returns early without the v1.66 update file.
    #[test]
    fn word_and_cap_equal_the_image() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        let words = code.words(0xC02A_1D5C, 11);
        for (k, &word) in words.iter().enumerate() {
            let want = if k == 9 { SOFT_ACOUSTIC_WORD } else { 0 };
            assert_eq!(word, u32::from(want), "mode {:#x}", 0x10 + k);
        }
        assert_eq!(code.immediate(0xC00A_A794), u32::from(RAISED_MAX));
        assert_eq!(code.immediate(0xC00A_A79C), u32::from(RAISED_MAX));
    }
}
