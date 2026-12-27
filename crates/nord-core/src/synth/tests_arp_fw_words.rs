//! The fold and generator constants of the step law against the ARM words of the OS update file
//! (`NS4_WAVE_TABLES`, v1.66; skips without it).

use super::*;
use crate::dsp_image::tests::{arm_literal, arm_word, code_v166};

/// The value of the rotated 8-bit immediate of an ARM data processing word.
fn imm(word: u32) -> u32 {
    (word & 0xFF).rotate_right(2 * ((word >> 8) & 0xF))
}

#[test]
fn the_fold_of_high_notes_is_the_arm_code_of_the_note_routine() {
    let Some(code) = code_v166() else { return };
    let top = u32::from(TOP_NOTE);
    // `sub r3, r4, #TOP`, `cmp r4, #TOP`, and the division by 12 (`umull` magic, `lsr #3`).
    assert_eq!(arm_word(&code, 0xC01E_82B0), 0xE244_3000 | top);
    assert_eq!(arm_word(&code, 0xC01E_82B8), 0xE354_0000 | top);
    assert_eq!(arm_literal(&code, 0xC01E_8298, 2), 0xAAAA_AAAB);
    assert_eq!(arm_word(&code, 0xC01E_82BC), 0xE1A0_31A2);
    // `add r3, r3, #1; add r3, r3, r3 lsl 1; sub r4, r4, r3 lsl 2`: note - 12 ((note-TOP)/12 + 1)
    for (at, op) in [
        (0xC01E_82C0, 0xE283_3001),
        (0xC01E_82C8, 0xE083_3083),
        (0xC01E_82D0, 0xE044_4103),
    ] {
        assert_eq!(arm_word(&code, at), op);
    }
    for note in (TOP_NOTE + 1)..=127 {
        let arm = note - 12 * ((note - TOP_NOTE) / 12 + 1);
        assert_eq!(u16::from(pool_note(0, &[note as u8])), arm, "{note}");
    }
}

#[test]
fn the_random_generator_constants_are_the_selector_words() {
    let Some(code) = code_v166() else { return };
    assert_eq!(arm_literal(&code, 0xC01D_C344, 12), RNG_MULTIPLIER);
    assert_eq!(arm_literal(&code, 0xC01D_C33C, 1), RNG_INCREMENT);
    assert_eq!(arm_literal(&code, 0xC01D_C610, 2), RNG_RESEED);
    // the feedback is four `eorlt r2, r2, #imm`
    let feedback = (0..4).fold(0, |x, k| {
        let op = arm_word(&code, 0xC01D_C380 + 4 * k);
        assert_eq!(op & 0xFFFF_F000, 0xB222_2000, "word {k}");
        x ^ imm(op)
    });
    assert_eq!(feedback, RNG_FEEDBACK);
}
