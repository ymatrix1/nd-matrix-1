//! The multi-tap reverb with the line-length tap block (`set_line_words`, opt-in
//! `FirmwareFx::reverb_line_words`): equal to the oracle fed the same words, and what the block
//! itself says about which of the two captures a delay line can use.

use super::fw_ext40::E40;
use super::fw_rvbm::{FwReverbMulti, FwReverbMultiF32};
use super::fw_rvbm_line_words::LINE_WORDS;
use super::tests_fw_rvbm_golden::{fnv, run_switched};
use super::tests_fw_rvbm_golden_data::Golden;
use super::tests_fw_rvbm_lines_data::{GOLDEN_LINES, GOLDEN_LINES_LONG};

/// VERIFIED (instance row `c[-13]`): words of the SDRAM delay line the tap lists step through.
const LINE_LEN: i32 = 0x5000;

fn check(cases: &[Golden]) {
    for g in cases {
        let out = run_switched::<E40>(g, g.calls, false, true);
        // No word of the line-length block crosses a buffer, so the circular rule does not matter.
        assert_eq!(out, run_switched::<E40>(g, g.calls, true, true));
        let flat = || out.iter().flatten().copied();
        let tag = format!("type {} noise {} calls {}", g.rvb_type, g.noise, g.calls);
        assert_eq!(
            flat().filter(|w| w & 0x7FFF_FFFF != 0).count(),
            g.nonzero,
            "{tag}"
        );
        assert_eq!(fnv(flat()), g.hash, "{tag}: hash of every output word");
    }
}

#[test]
fn e40_port_with_line_words_reproduces_the_oracle_fingerprints() {
    check(&GOLDEN_LINES);
}

#[test]
fn e40_port_with_line_words_equals_the_oracle_over_the_whole_tail() {
    check(&GOLDEN_LINES_LONG);
}

/// Every list word of the line-length block is a step shorter than the line it walks. The
/// committed block holds 18 words that are not (bits 31 and 30 flag them).
#[test]
fn the_line_length_block_stays_inside_the_line_and_the_committed_one_does_not() {
    for (k, t) in FwReverbMultiF32::TYPES.into_iter().enumerate() {
        let mut committed = FwReverbMultiF32::new(t).unwrap();
        for (color, block) in LINE_WORDS[k].iter().enumerate() {
            assert!(committed.set_color(color));
            let mut outside = 0;
            for &(a, w) in block {
                assert!(
                    (w as i32).abs() < LINE_LEN,
                    "type {t} colour {color} {a:#x}: {w:#010x}"
                );
                outside += usize::from((committed.word(a) as i32).unsigned_abs() >= 0x5000);
            }
            assert_eq!(outside, 18, "type {t} colour {color}");
        }
    }
}

#[test]
fn the_switch_survives_type_and_colour_changes_and_turns_off_again() {
    let mut r = FwReverbMulti::new(8).unwrap();
    r.set_line_words(true);
    assert!(r.set_color(2) && r.set_type(9));
    let k = 7; // type 9 in `TYPES`
    assert!(LINE_WORDS[k][2].iter().all(|&(a, w)| r.word(a) == w));
    r.set_line_words(false);
    let mut plain = FwReverbMulti::new(9).unwrap();
    assert!(plain.set_color(2));
    for &(a, _) in &LINE_WORDS[k][2] {
        assert_eq!(r.word(a), plain.word(a), "{a:#x}");
    }
}
