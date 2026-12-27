//! `Piano String Res Level` as the ARM applies it to the struck key's voices
//! (`docs/research/piano-resonance-voices.md` s6).
//!
//! VERIFIED (ARM runs of `0xC00C07D8` and `0xC00C06D4`, OS v1.66,
//! `tools/arm_piano_string_res_level.py`; test `gain_words_equal_the_arm`):
//!
//! ```text
//! L = trunc(10^((menu + file + soft) / 20) * 2^23)    menu -6..6 dB, file byte 0x5CD,
//!                                                      soft -3 dB: Soft timbre, class 5 or 6
//! n = positive terms,  t = floor(2^23 / sqrt(n))      (0 for n = 0)
//! g = min(floor(floor(floor(sum * t / 2^23) * 3 / 16) * L / 2^23), 0x7FFFFF)
//! ```

/// VERIFIED: the offset of the Soft timbre on a grand or upright, dB (`0xC00C07E0..0xC00C0800`,
/// timbre mode `0x19`).
/// Checked by `tests::the_soft_offset_is_the_move_of_the_arm`.
pub(super) const SOFT_ACOUSTIC_DB: i32 = -3;

/// VERIFIED: the ARM's `1 / sqrt(n)` table holds 15 entries (`floor(2^23 / sqrt(n))`); the word
/// after them is not part of it. Checked by `tools/arm_piano_string_res_level.py`, which reads the
/// table the firmware builds at boot, and `the_sqrt_table_stops_at_15_terms`. ASSUMED: a larger count takes the last entry (not reachable
/// with a hand's worth of held keys).
/// The table is built at run time; no committed check counts its entries.
const MAX_TERMS: u32 = 15;

/// The largest gain word the routine returns.
const MAX_GAIN_Q23: u64 = 0x7F_FFFF;

/// The level word `L` of the menu's linear gain and the dB offsets the firmware adds to it.
pub(super) fn level_word(menu_gain: f32, offset_db: i32) -> u32 {
    let offset = 10.0f64.powf(f64::from(offset_db) / 20.0);
    (f64::from(menu_gain) * offset * f64::from(1u32 << 23)) as u32
}

fn inv_sqrt_q23(n: u32) -> u64 {
    if n == 0 {
        return 0;
    }
    (f64::from(1u32 << 23) / f64::from(n.min(MAX_TERMS)).sqrt()) as u64
}

/// The gain word of the voice of one partial: `sum` of its `n` positive Q23 terms under the
/// level word `level`.
pub(super) fn struck_gain_q23(sum: u32, n: u32, level: u32) -> u32 {
    let scaled = (u64::from(sum) * inv_sqrt_q23(n)) >> 23;
    let scaled = (scaled * 3) >> 4;
    ((scaled * u64::from(level)) >> 23).min(MAX_GAIN_Q23) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_words_equal_the_arm() {
        // (menu dB, file dB + Soft offset, word at `0xC0539584`) as the ARM wrote it:
        // Velvet Grand (file 0 dB) and Felt Upright (file -2 dB), timbre off and Soft.
        for (menu, offset, want) in [
            (-6, 0, 4_204_263u32),
            (-6, -3, 2_976_390),
            (-3, 0, 5_938_679),
            (0, 0, 8_388_608),
            (0, -3, 5_938_679),
            (3, 0, 11_849_223),
            (6, 0, 16_737_473),
            (6, -3, 11_849_223),
            (-6, -2, 3_339_564),
            (-6, -5, 2_364_230),
            (0, -2, 6_663_308),
            (0, -5, 4_717_260),
            (3, -2, 9_412_172),
            (6, -2, 13_295_047),
        ] {
            let gain = 10.0f32.powf(menu as f32 / 20.0);
            let got = level_word(gain, offset);
            // The engine keeps the menu gain as `f32`, which is within 1 LSB.
            assert!(got.abs_diff(want) <= 1, "menu {menu} {offset}: {got}");
        }
        assert_eq!(level_word(1.0, 0), 1 << 23);
    }

    /// Terms, then three `(level word, result)` pairs.
    type Case<'a> = (&'a [i32], [(u32, u32); 3]);

    #[test]
    fn gain_words_equal_the_arm() {
        // (terms, level word, result of `0xC00C06D4`); the terms are chosen, not from a file.
        const M: i32 = 0x80_0000;
        let cases: [Case; 5] = [
            (
                &[M],
                [
                    (4_204_263, 788_299),
                    (8_388_608, 1_572_864),
                    (16_737_473, 3_138_276),
                ],
            ),
            (
                &[5_872_025, 2_516_582],
                [
                    (4_204_263, 557_411),
                    (8_388_608, 1_112_182),
                    (16_737_473, 2_219_094),
                ],
            ),
            (
                &[3_000_000, 0, -5],
                [
                    (4_204_263, 281_917),
                    (8_388_608, 562_499),
                    (16_737_473, 1_122_333),
                ],
            ),
            (
                &[4_000_000; 6],
                [
                    (4_204_263, 920_739),
                    (8_388_608, 1_837_116),
                    (16_737_473, 3_665_528),
                ],
            ),
            (
                &[M; 8],
                [
                    (4_204_263, 2_229_646),
                    (8_388_608, 4_448_730),
                    (16_737_473, 0x7F_FFFF),
                ],
            ),
        ];
        for (terms, levels) in cases {
            // The routine sums every term and counts the positive ones.
            let sum = terms.iter().sum::<i32>() as u32;
            let n = terms.iter().filter(|t| **t > 0).count() as u32;
            for (level, want) in levels {
                assert_eq!(struck_gain_q23(sum, n, level), want, "{terms:?} {level}");
            }
        }
        assert_eq!(struck_gain_q23(0, 0, 1 << 23), 0);
    }

    /// `cmp r1, #0x19`, `mvneq r6, #2` (-3) at `0xC00C07E0`. Skips without the v1.66 update file.
    #[test]
    fn the_soft_offset_is_the_move_of_the_arm() {
        use crate::dsp_image::test_matrix::{arm_word, with_v166_code};
        with_v166_code(|code| {
            assert_eq!(arm_word(code, 0xC00C_07E0), 0xE351_0019);
            assert_eq!(
                arm_word(code, 0xC00C_07E8),
                0x03E0_6000 | !SOFT_ACOUSTIC_DB as u32
            );
        });
    }

    #[test]
    fn the_sqrt_table_stops_at_15_terms() {
        assert_eq!(inv_sqrt_q23(14), 2_241_949);
        assert_eq!(inv_sqrt_q23(15), 2_165_929);
        assert_eq!(inv_sqrt_q23(16), inv_sqrt_q23(15));
    }

    /// `mvneq r6, #2` at ARM `0xC00C07E8`. Returns early without the v1.66 update file.
    #[test]
    fn the_soft_offset_equals_the_image() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        assert_eq!(code.instruction(0xC00C_07E8) >> 21 & 0xF, 0xF, "not an mvn");
        assert_eq!(!code.immediate(0xC00C_07E8) as i32, SOFT_ACOUSTIC_DB);
    }
}
