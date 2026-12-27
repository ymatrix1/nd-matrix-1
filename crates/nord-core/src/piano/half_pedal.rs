//! The release under a half pedal as the firmware damps it (`--firmware-piano-half-pedal`,
//! opt-in). Research: `docs/research/piano-half-pedal.md`.
//!
//! VERIFIED (ARM runs of OS v1.66, `tools/arm_piano_half_pedal.py`): at a release under
//! CC64 = 64 the `F16` word of each voice is entry `key_code + offset` of the image's decay table,
//! `key_code` being the sound's per-key release code. On the two-voice classes the audible (main)
//! voice takes offset 15; the single-voice classes take 0; the Clavinet holds. The table is the
//! release law of `npno_level/fw_facts.rs` (`44 ms * 2^((code - 46) / 6)`, within 2.2 %), so the
//! port computes the time and reads nothing from the image.
//!
//! The ARM also writes offset 28 to the extra voice, but the sample DSP holds that voice at gain 0
//! (`docs/research/smp-slew.md` s6). The engine still starts it by default, so here it falls with
//! the main voice: its own, longer time would be a tail the hardware never plays.

use super::npno_level::NpnoLevel;

/// VERIFIED: offset of the main voice on a two-voice class (`tools/arm_piano_half_pedal.py`,
/// Velvet Grand and EP1, 6 of 6 notes).
const MAIN_OFFSET: u8 = 15;
/// VERIFIED (listing `0xC00B7288..0xC00B728C`, `cmp r3, #0x64`): the last code of the table.
/// Checked by `tests::the_last_code_is_the_compare_of_the_arm`.
const MAX_CODE: u8 = 100;
/// VERIFIED: the class whose half pedal release writes `F16 = 1.0` (Clavinet D6, 3 of 3 runs).
/// Checked by `tools/arm_piano_half_pedal.py`.
const CLAVINET_CLASS: u8 = 4;

/// What a half pedal does to one released voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum HalfDamping {
    /// The voice keeps sounding until the pedal moves.
    Hold,
    /// Time constant of the fall, in seconds.
    Tau(f32),
}

/// The damping of a voice of `key`.
pub(super) fn damping(model: &NpnoLevel, key: u8) -> HalfDamping {
    if model.class() == CLAVINET_CLASS {
        return HalfDamping::Hold;
    }
    let offset = if model.has_added_voice() {
        MAIN_OFFSET
    } else {
        0
    };
    let code = model
        .key_release_code(key)
        .saturating_add(offset)
        .min(MAX_CODE);
    HalfDamping::Tau(model.tau_s_of_code(code))
}

#[cfg(test)]
mod tests {
    use super::super::npno_level::{set_facts, test_image};
    use super::super::{NpnoSound, PianoLayer};
    use super::*;
    use std::sync::Arc;

    fn model(class: u8, code: u8) -> NpnoLevel {
        let mut image = test_image(60, &[(0, 0, 0)], 0);
        set_facts(&mut image, 0x0464, 0, 0);
        image[0x238 + 60] = code;
        image[0x44] = class;
        NpnoLevel::parse(&image).expect("model")
    }

    fn near(got: HalfDamping, want: f32) -> bool {
        matches!(got, HalfDamping::Tau(t) if (t - want).abs() < 1e-5)
    }

    #[test]
    fn the_release_code_takes_the_offset_of_its_class() {
        // Code 46: 61 on a two-voice class (44 ms * 2^2.5).
        assert!(near(
            damping(&model(5, 46), 60),
            0.044 * 2.0f32.powf(15.0 / 6.0)
        ));
        assert!(near(damping(&model(15, 46), 60), 0.044), "single voice");
        assert_eq!(damping(&model(4, 46), 60), HalfDamping::Hold);
        // Past the table the last entry holds.
        assert_eq!(damping(&model(5, 90), 60), damping(&model(5, 85), 60));
    }

    fn layer(class: u8) -> PianoLayer {
        let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 96_000], 48_000.0);
        sound.firmware_level = Some(Arc::new(model(class, 46)));
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(Arc::new(sound)));
        piano.firmware_half_pedal = true;
        piano
    }

    /// Envelope of the main voice, or of the extra one.
    fn env_of(piano: &PianoLayer, added: bool) -> f32 {
        piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample && v.extra == added)
            .map_or(0.0, |v| v.env)
    }

    fn env(piano: &PianoLayer) -> f32 {
        env_of(piano, false)
    }

    fn render(piano: &mut PianoLayer, samples: usize) {
        for _ in 0..samples {
            piano.render_frame();
        }
    }

    #[test]
    fn a_half_pedal_release_takes_the_firmware_time_until_the_lift() {
        let mut piano = layer(5);
        piano.damper_half = true;
        piano.note_on(60, 100);
        piano.note_off(60);
        render(&mut piano, 4800);
        let held = env(&piano);
        let tau = 0.044 * 2.0f32.powf(15.0 / 6.0);
        assert!((held - (-0.1 / tau).exp()).abs() < 1e-3, "{held}");
        // The extra voice, muted on the hardware, does not outlast it.
        let added = env_of(&piano, true);
        assert!((added - held).abs() < 1e-6, "{added} {held}");
        // After the lift the engine's own release goes on (80 ms).
        piano.damper_half = false;
        render(&mut piano, 960);
        assert!((env(&piano) - held * (-0.02f32 / 0.080).exp()).abs() < 1e-3);
    }

    #[test]
    fn the_clavinet_holds_and_the_switch_off_keeps_the_engine_time() {
        let mut clav = layer(4);
        clav.damper_half = true;
        clav.note_on(60, 100);
        clav.note_off(60);
        render(&mut clav, 4800);
        assert!((env(&clav) - 1.0).abs() < 1e-6, "{}", env(&clav));
        let mut off = layer(5);
        off.firmware_half_pedal = false;
        off.damper_half = true;
        off.note_on(60, 100);
        off.note_off(60);
        render(&mut off, 4800);
        assert!((env(&off) - (-0.1f32 / 0.180).exp()).abs() < 1e-3);
    }

    /// A tail that was already falling when the pedal went half keeps its release.
    #[test]
    fn a_tail_released_with_the_pedal_up_is_left_alone() {
        let mut piano = layer(5);
        piano.note_on(60, 100);
        piano.note_off(60);
        render(&mut piano, 480);
        let before = env(&piano);
        piano.damper_half = true;
        render(&mut piano, 480);
        assert!((env(&piano) - before * (-0.01f32 / 0.080).exp()).abs() < 1e-3);
    }

    /// A strike under a half pedal takes the second normal stroke as its extra voice, and the
    /// key-up follows it; without the switch, or with the pedal up, the damper-down stroke.
    #[test]
    fn a_strike_under_a_half_pedal_drops_the_damper_down_stroke() {
        for (switch, half, res) in [
            (true, true, false),
            (true, false, true),
            (false, true, true),
        ] {
            let mut piano = layer(5);
            piano.firmware_half_pedal = switch;
            piano.damper_half = half;
            piano.note_on(60, 100);
            assert_eq!(piano.struck_string_res(60), res, "{switch} {half}");
        }
    }

    /// `cmp r3, #100` then `movcs r3, #100` at `0xC00B7288`. Skips without the v1.66 update file.
    #[test]
    fn the_last_code_is_the_compare_of_the_arm() {
        use crate::dsp_image::test_matrix::{arm_word, with_v166_code};
        with_v166_code(|code| {
            assert_eq!(
                arm_word(code, 0xC00B_7288),
                0xE353_0000 | u32::from(MAX_CODE)
            );
            assert_eq!(
                arm_word(code, 0xC00B_728C),
                0x23A0_3000 | u32::from(MAX_CODE)
            );
        });
    }

    /// `cmp r3, #0x64` at ARM `0xC00B7288`. Returns early without the v1.66 update file.
    #[test]
    fn the_last_code_equals_the_image() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        assert_eq!(code.immediate(0xC00B_7288), u32::from(MAX_CODE));
    }

    /// The image's decay table at ARM `0xC052B8C8` (entry `code`, negated Q23 `F16`) against the
    /// release law: within 2.22 % at codes 13..=83. Returns early without the v1.66 update file.
    #[test]
    fn the_decay_table_follows_the_release_law() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        let image = super::super::npno_level::test_image(60, &[(0, 0, 0)], 0);
        let model = NpnoLevel::parse(&image).unwrap();
        for (k, word) in code.words(0xC052_B8C8 + 4 * 13, 71).into_iter().enumerate() {
            let f16 = -f64::from(word as i32) / 8_388_608.0;
            let tau = -2.0 / (f16.ln() * 43_402.34);
            let law = f64::from(model.tau_s_of_code(13 + k as u8));
            assert!((law / tau - 1.0).abs() < 0.0222, "code {}", 13 + k);
        }
    }
}
