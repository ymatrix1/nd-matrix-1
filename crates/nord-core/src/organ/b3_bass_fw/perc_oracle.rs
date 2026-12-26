//! Oracle render of the B3 percussion words (research `docs/research/organ-percussion-oracle.md`).
//!
//! The real ARM key-down words of note 60 are applied to the bit exact B3 processor `0x121E2B` (D286) with the percussion block of `b3_perc_fw`, and the
//! output of a percussion-on run is compared with the percussion-off run. Needs the user's OS
//! update file (`NS4_WAVE_TABLES`); the tests skip without it.
//!
//! [organ-percussion-oracle-words.csv] lists the words in message order. The window, generator
//! weight, `G` and carrier words have no value there (D128): they are computed from the update
//! file for note 60 with drawbars `888800000`, bit exact with the former captured values
//! (`WORDS_FNV`). The voice record words are our capture of the ARM output.
//!
//! These runs never hold the gate `DM 0xB44C2` positive before the key-down, so the envelope
//! `DM 0xB44B4` stays at 0 and the percussion is silent; `perc_env_oracle` charges it (D465).

#![cfg(test)]

use super::{real_image, BassImage, Machine};
use crate::organ::b3_bass_alloc::gen_weight;
use crate::organ::b3_fw_keys::B3Keys;
use crate::organ::b3_perc_fw::perc_block;

const WORDS: &str =
    include_str!("../../../../../docs/research/data/organ-percussion-oracle-words.csv");
const B3_INSTALL_DELTA: &str =
    include_str!("../../../../../docs/research/data/b3-fw-install-delta.csv");

fn parse(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap()
}

/// Check value of the computed words of the three cases (`address`, `bits`, little endian).
const WORDS_FNV: u64 = 0x0cd4_f6e4_57f3_56bd;

const GEN: u32 = 0x9_510A;
const W1: u32 = 0x9_51F1;
const W2: u32 = 0x9_5241;
/// The gain word `G` and the percussion carrier.
const G: u32 = 0xB_44C9;
const CARRIER: u32 = 0xB_44CB;

/// Whether the word at `address` is computed from the update file.
fn computed(address: u32) -> bool {
    (GEN..W2 + 80).contains(&address) || address == G || address == CARRIER
}

/// `(dm_word, value)` of the key-down of `case` (`off_perc`, `second`, `third`), in message order.
pub(super) fn words(image: &BassImage, case: &str) -> Vec<(u32, u32)> {
    let mut keys = B3Keys::new(&image.keys);
    keys.set_registration(&[8, 8, 8, 8, 0, 0, 0, 0, 0], case == "third");
    keys.key_down(60);
    let (w1, w2) = keys.windows();
    let mut held = [0u8; (W1 - GEN) as usize];
    WORDS
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|f| f[0] == case && f[1] == "on")
        .map(|f| {
            let at = parse(f[2]);
            let value = match at {
                G => keys.g().to_bits(),
                CARRIER => (2.0 * w2.iter().sum::<f32>()).to_bits(),
                _ if (W2..W2 + 80).contains(&at) => w2[(at - W2) as usize].to_bits(),
                _ if (W1..W2).contains(&at) => w1[(at - W1) as usize].to_bits(),
                _ if (GEN..W1).contains(&at) => {
                    let wheel = (at - GEN) as usize;
                    held[wheel] += 1;
                    gen_weight(&image.alloc, wheel, held[wheel])
                }
                _ => parse(f[3]),
            };
            (at, value)
        })
        .collect()
}

#[test]
fn the_words_file_holds_no_table_values() {
    for line in WORDS.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        assert_eq!(f.len(), 4, "{line}");
        assert_eq!(f[3].is_empty(), computed(parse(f[2])), "{line}");
    }
}

#[test]
fn the_computed_words_equal_the_capture() {
    let Some(image) = real_image() else { return };
    let bytes: Vec<u8> = ["off_perc", "second", "third"]
        .iter()
        .flat_map(|c| words(&image, c))
        .filter(|w| computed(w.0))
        .flat_map(|(a, v)| [a.to_le_bytes(), v.to_le_bytes()])
        .flatten()
        .collect();
    assert_eq!(bytes.len(), 8 * 50);
    let fnv = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    assert_eq!(fnv, WORDS_FNV);
}

/// Output of `calls` calls (2 frames each, left sample only) after the block of
/// `(enabled, fast, soft)` and the key-down words of `case` (note 60).
pub(super) fn render(
    image: &BassImage,
    case: &str,
    block: (bool, bool, bool),
    calls: usize,
) -> Vec<f32> {
    let mut m = Machine::new();
    m.load_image(&image.csv);
    m.load_image(B3_INSTALL_DELTA);
    m.set_programs(Some(&image.gen), &image.b3);
    for (w, v) in perc_block(block.0, block.1, block.2) {
        m.wr(w, v);
    }
    for (w, v) in words(image, case) {
        m.wr(w, v);
    }
    (0..calls).flat_map(|_| m.step()).collect()
}

/// RMS per window of `win` samples.
pub(super) fn envelope(x: &[f32], win: usize) -> Vec<f64> {
    x.chunks(win)
        .map(|c| (c.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / c.len() as f64).sqrt())
        .collect()
}

/// Output of `render` with the percussion key weight (`0x95241 + n - 24 [+ 7]`) and the carrier
/// `0xB44CB` muted: the control run (same dry gain, same drawbar words).
pub(super) fn render_muted(
    image: &BassImage,
    case: &str,
    block: (bool, bool, bool),
    calls: usize,
    shift: u32,
) -> Vec<f32> {
    let mut m = Machine::new();
    m.load_image(&image.csv);
    m.load_image(B3_INSTALL_DELTA);
    m.set_programs(Some(&image.gen), &image.b3);
    for (w, v) in perc_block(block.0, block.1, block.2) {
        m.wr(w, v);
    }
    for (w, v) in words(image, case) {
        let muted = w == 0x9_5241 + 36 + shift || w == 0xB_44CB;
        m.wr(w, if muted { 0 } else { v });
    }
    (0..calls).flat_map(|_| m.step()).collect()
}

const CALLS: usize = 3_000;

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max)
}

#[test]
fn with_an_uncharged_envelope_the_block_does_not_reach_the_output() {
    // VERIFIED (run): with `DM 0xB44B4 = 0` speed, level and `0xB44EB` leave the output bit
    // identical (the partial has gain 0).
    let Some(image) = real_image() else { return };
    let base = render(&image, "second", (true, false, false), CALLS);
    for blk in [(true, true, false), (true, false, true), (true, true, true)] {
        assert_eq!(
            max_abs_diff(&base, &render(&image, "second", blk, CALLS)),
            0.0,
            "{blk:?}"
        );
    }
}

#[test]
fn with_an_uncharged_envelope_the_key_weight_and_carrier_are_silent() {
    // VERIFIED (run): muting `DM 0x95241 + (n - 24) [+ 7]` and `0xB44CB` changes nothing while the
    // envelope is uncharged.
    let Some(image) = real_image() else { return };
    let blk = (true, false, false);
    for (case, shift) in [("second", 0), ("third", 7)] {
        let on = render(&image, case, blk, CALLS);
        let muted = render_muted(&image, case, blk, CALLS, shift);
        assert_eq!(max_abs_diff(&on, &muted), 0.0, "{case}");
    }
}

#[test]
fn percussion_enable_scales_the_processor_output_by_the_dry_gain_0_7() {
    // VERIFIED (run): same key words, block disabled (`0xB44C0 = 1.0`) against enabled
    // (`0.7`): the output rms ratio is 0.700000 for every block variant.
    let Some(image) = real_image() else { return };
    let off = render(&image, "off_perc", (false, false, false), CALLS);
    let rms = |x: &[f32]| envelope(&x[x.len() / 2..], x.len() / 2)[0];
    for blk in [(true, false, false), (true, true, true)] {
        let on = render(&image, "off_perc", blk, CALLS);
        let ratio = rms(&on) / rms(&off);
        assert!((ratio - 0.7).abs() < 1e-5, "{blk:?} {ratio}");
    }
}

#[test]
fn with_an_uncharged_envelope_the_item_words_change_only_the_drawbar_write_rule() {
    // VERIFIED (run): the 2nd and the 3rd harmonic key-down differ from the key-down without
    // percussion by the same small amount (peak 2.6e-3 of 4.5e-2), i.e. not by the harmonic.
    let Some(image) = real_image() else { return };
    let blk = (true, false, false);
    let none = render(&image, "off_perc", blk, CALLS);
    let d2 = max_abs_diff(&none, &render(&image, "second", blk, CALLS));
    let d3 = max_abs_diff(&none, &render(&image, "third", blk, CALLS));
    assert!(d2 > 1e-3 && d2 < 4e-3, "{d2}");
    assert_eq!(d2, d3);
}
