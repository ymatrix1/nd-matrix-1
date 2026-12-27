//! Cutoff knob to firmware word to filter corner (`SynthLayer::knob_words`, D490;
//! on by default since D1314a, `--legacy-synth-knob-words` opts out).
//!
//! The strip chain without it turns the displayed cutoff into a strip word with the inverse of the
//! **idle** ramp and back (`strip_map.rs`, ASSUMED), which saturates at 10.9 kHz. The firmware
//! does neither: the ARM hands the stored knob to its cutoff sender and writes common word 1
//! (`fw_knob_laws::cutoff_word_for_knob`), and the pass of a sounding voice reads that word as a
//! semitone index `word / 2^24 + 52` with the corner `13.75 Hz * 2^(index / 12)`, `R` clipped at
//! 1.99 (`fw_cutoff_env.rs`). Envelope, key tracking and LFO add semitones to the same index, so
//! the host applies this map to the static cutoff and keeps its multipliers.
//!
//! VERIFIED: stored knob = the value cell the firmware hands its cutoff sender, on 225 layers of 96
//! factory programs recalled by the ARM (`docs/research/data/synth-knob-words-recall.csv`,
//! `tools/synth_knob_words.py recall`); the decoder's knob of each factory file equals that cell
//! (`the_decoded_cutoff_knobs_equal_the_cells_of_the_firmware_recall`, needs the factory bank).
//! VERIFIED: word to `R` for all 128 knobs on the ORG core 2 pass, 2.8 cent after the harness
//! offset (`synth-knob-words-oracle.csv`); tests below.

use std::sync::atomic::{AtomicU64, Ordering};

use super::{cutoff_word_for_knob, fw_cutoff_hz_of_knob, fw_hz_of_r, FW_R_CLIP};
use crate::cbin::FILTER_CUTOFF_HZ_TABLE;

/// VERIFIED: common word 1 counts `2^24` per semitone (`synth-knob-words-oracle.csv`, test
/// `every_knob_word_gives_the_oracle_coefficient`, max err 2.8 cent).
const WORD_UNIT: f32 = (1u32 << 24) as f32;
/// VERIFIED: knob 52 is word 0 (same CSV, test `every_knob_word_gives_the_oracle_coefficient`).
const INDEX_OFFSET: f32 = 52.0;

/// Semitone cutoff index of an integer knob: `word / 2^24 + 52` (equal to the knob up to 117).
pub fn cutoff_index_of_knob(knob: u8) -> f32 {
    cutoff_word_for_knob(knob) as f32 / WORD_UNIT + INDEX_OFFSET
}

/// Corner in Hz of a cutoff index, clipped at `R = 1.99`.
pub fn corner_hz_of_index(index: f32) -> f32 {
    fw_cutoff_hz_of_knob(index).min(fw_hz_of_r(FW_R_CLIP))
}

/// Fractional panel knob of a displayed cutoff. `stored` wins while the value still is its
/// display (the table repeats a few values, so the display alone does not name the knob).
///
/// ASSUMED between table entries (morph, edits): geometric interpolation of the display.
pub fn panel_knob_of_hz(hz: f32, stored: Option<u8>) -> f32 {
    if let Some(k) = stored.filter(|&k| FILTER_CUTOFF_HZ_TABLE[usize::from(k.min(127))] == hz) {
        return f32::from(k.min(127));
    }
    let above = FILTER_CUTOFF_HZ_TABLE.partition_point(|&t| t < hz);
    if above == 0 {
        return 0.0;
    }
    if above >= 128 {
        return 127.0;
    }
    let (lo, hi) = (
        FILTER_CUTOFF_HZ_TABLE[above - 1],
        FILTER_CUTOFF_HZ_TABLE[above],
    );
    (above - 1) as f32 + (hz / lo).ln() / (hi / lo).ln()
}

/// One slot per stored knob (clipped to 127) and one for none: the last `(hz, ratio)` bits,
/// `hz` in the upper half. One word per slot, so threads never read a torn pair. An empty slot
/// holds `hz = 0`, which returns before the look-up.
static LAST_RATIO: [AtomicU64; 129] = [const { AtomicU64::new(0) }; 129];

/// Corner the firmware gives a displayed cutoff, as a factor on that display value.
///
/// The voices call it once per sample with an unchanged cutoff unless something modulates it,
/// so the last result of each stored knob is kept. The result is a pure function of the two
/// arguments. No allocation, lock or thread local.
pub fn cutoff_word_ratio(hz: f32, stored: Option<u8>) -> f32 {
    if !(hz.is_finite() && hz > 0.0) {
        return 1.0;
    }
    // `stored` above 127 reads the last table entry, as 127 does.
    let slot = &LAST_RATIO[stored.map_or(128, |k| usize::from(k.min(127)))];
    let last = slot.load(Ordering::Relaxed);
    if (last >> 32) as u32 == hz.to_bits() {
        return f32::from_bits(last as u32);
    }
    let ratio = computed_ratio(hz, stored);
    slot.store(
        u64::from(hz.to_bits()) << 32 | u64::from(ratio.to_bits()),
        Ordering::Relaxed,
    );
    ratio
}

/// [`cutoff_word_ratio`] of a positive finite `hz`, computed.
fn computed_ratio(hz: f32, stored: Option<u8>) -> f32 {
    let knob = panel_knob_of_hz(hz, stored);
    let (lo, frac) = (knob.floor() as u8, knob.fract());
    let a = cutoff_index_of_knob(lo);
    let b = cutoff_index_of_knob(lo.saturating_add(1).min(127));
    corner_hz_of_index(a + (b - a) * frac) / hz
}

/// Static corner of a displayed cutoff as a factor on that display value, **unclipped**
/// (`--synth-fw-cutoff`): the firmware clips `R` after the envelope, key and LFO terms joined the
/// index, so the clip belongs after the whole product, not on the static term.
///
/// VERIFIED: the corner of the word in the full LLE machine (ORG and PNO core 2, note 60) is
/// `13.75 Hz * 2^(knob / 12)` within 0.2 cent (`synth-fw-cutoff-lle.csv`, test
/// `the_fw_cutoff_base_equals_the_lle_corner`).
pub fn fw_cutoff_ratio(hz: f32, stored: Option<u8>) -> f32 {
    if !(hz.is_finite() && hz > 0.0) {
        return 1.0;
    }
    let knob = panel_knob_of_hz(hz, stored);
    let (lo, frac) = (knob.floor() as u8, knob.fract());
    let a = cutoff_index_of_knob(lo);
    let b = cutoff_index_of_knob(lo.saturating_add(1).min(127));
    fw_cutoff_hz_of_knob(a + (b - a) * frac) / hz
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kept_ratio_equals_the_computed_one_bit_for_bit() {
        let mut values: Vec<f32> = FILTER_CUTOFF_HZ_TABLE.to_vec();
        values.extend(FILTER_CUTOFF_HZ_TABLE.map(|hz| hz * 1.013));
        values.extend([1.0e-3, 13.0, 40_000.0]);
        let stored = (0..=255).map(Some).chain([None]);
        for stored in stored {
            for &hz in &values {
                let want = computed_ratio(hz, stored).to_bits();
                // the miss that fills the slot, then the hit
                for _ in 0..2 {
                    let got = cutoff_word_ratio(hz, stored).to_bits();
                    assert_eq!(got, want, "{hz} {stored:?}");
                }
            }
        }
    }

    #[test]
    fn threads_that_share_a_slot_read_their_own_ratio() {
        std::thread::scope(|s| {
            for hz in [200.0f32, 1234.5, 5000.0, 9999.0] {
                s.spawn(move || {
                    let want = computed_ratio(hz, None).to_bits();
                    for _ in 0..20_000 {
                        assert_eq!(cutoff_word_ratio(hz, None).to_bits(), want);
                    }
                });
            }
        });
    }

    const RECALL: &str = include_str!("../../../../docs/research/data/synth-knob-words-recall.csv");
    const ORACLE: &str = include_str!("../../../../docs/research/data/synth-knob-words-oracle.csv");

    fn hex(s: &str) -> u32 {
        u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap()
    }

    #[test]
    fn the_fw_cutoff_base_equals_the_lle_corner() {
        const LLE: &str = include_str!("../../../../docs/research/data/synth-fw-cutoff-lle.csv");
        let mut n = 0;
        for line in LLE.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let knob: u8 = f[0].parse().unwrap();
            let lle = fw_hz_of_r(f32::from_bits(hex(f[3])));
            let hz = FILTER_CUTOFF_HZ_TABLE[usize::from(knob)];
            let got = hz * fw_cutoff_ratio(hz, Some(knob));
            let cent = 1200.0 * (got / lle).log2();
            assert!(cent.abs() < 0.2, "knob {knob} {}: {cent} cent", f[2]);
            n += 1;
        }
        assert_eq!(n, 10);
    }

    #[test]
    fn the_firmware_recall_hands_the_stored_knob_to_the_cutoff_sender() {
        let mut n = 0;
        for line in RECALL.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            assert_eq!(f[4], f[11], "{} layer {}", f[0], f[1]);
            n += 1;
        }
        assert!(n >= 96, "{n}");
    }

    /// What [`SynthLayer::knob_words`] starts from: the knob our decoder reads from each factory
    /// file, against the cell the ARM handed its cutoff sender when it recalled that program.
    #[test]
    fn the_decoded_cutoff_knobs_equal_the_cells_of_the_firmware_recall() {
        let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
            return;
        };
        let names: Vec<String> = archive.entries().iter().map(|e| e.name.clone()).collect();
        let mut programs = std::collections::BTreeMap::new();
        let mut layers = 0;
        for line in RECALL.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let synth = programs.entry(f[0]).or_insert_with(|| {
                let tail = format!("/{}.ns4p", f[0]);
                let mut hits = names.iter().filter(|n| n.ends_with(&tail));
                let entry = hits.next().unwrap_or_else(|| panic!("no program {}", f[0]));
                assert!(hits.next().is_none(), "two programs named {}", f[0]);
                let bytes = archive.read_entry(&mut file, entry).unwrap();
                let parsed = crate::cbin::CbinFile::parse(&bytes).unwrap();
                parsed.decode_program().unwrap().synth
            });
            let layer =
                [&synth.layer_a, &synth.layer_b, &synth.layer_c][f[1].parse::<usize>().unwrap()];
            let cell: u8 = f[11].parse().unwrap();
            assert_eq!(
                layer.filter_cutoff_knob,
                Some(cell),
                "{} layer {}",
                f[0],
                f[1]
            );
            layers += 1;
        }
        assert_eq!((programs.len(), layers), (96, 225));
    }

    #[test]
    fn every_knob_word_gives_the_oracle_coefficient() {
        let mut n = 0;
        for line in ORACLE.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let (knob, word, r): (u8, u32, f32) =
                (f[0].parse().unwrap(), hex(f[1]), f[2].parse().unwrap());
            assert_eq!(cutoff_word_for_knob(knob) as u32, word, "knob {knob}");
            n += 1;
            if r >= FW_R_CLIP - 1e-3 {
                assert!(corner_hz_of_index(cutoff_index_of_knob(knob)) >= fw_hz_of_r(1.98));
                continue;
            }
            // the synthetic voice of this harness sits 25.2 cent sharp on every knob
            let want = crate::synth::fw_hz_of_r(r) / 2.0f32.powf(25.23 / 1200.0);
            let got = corner_hz_of_index(cutoff_index_of_knob(knob));
            let cent = 1200.0 * (got / want).log2();
            assert!(cent.abs() < 3.0, "knob {knob}: {cent} cent");
        }
        assert_eq!(n, 128);
    }

    #[test]
    fn stored_knobs_are_exact_and_other_values_interpolate() {
        // the display repeats 1200 Hz at knobs 77 and 78
        assert_eq!(panel_knob_of_hz(1200.0, Some(78)), 78.0);
        assert_eq!(panel_knob_of_hz(277.0, None), 52.0);
        let mid = panel_knob_of_hz(285.0, Some(52));
        assert!((52.0..53.0).contains(&mid), "{mid}");
        assert_eq!(panel_knob_of_hz(1.0, None), 0.0);
        assert_eq!(panel_knob_of_hz(99_000.0, None), 127.0);
    }

    #[test]
    fn the_ratio_is_display_rounding_up_to_117_and_opens_above_the_old_10_9_khz_clip() {
        for knob in 0u8..=117 {
            let hz = FILTER_CUTOFF_HZ_TABLE[usize::from(knob)];
            let r = cutoff_word_ratio(hz, Some(knob));
            assert!((r - 1.0).abs() < 0.06, "knob {knob}: {r}");
        }
        let top = FILTER_CUTOFF_HZ_TABLE[127] * cutoff_word_ratio(32_000.0, Some(127));
        assert!((30_000.0..31_000.0).contains(&top), "{top}");
        assert!(crate::synth::strip_map::strip_cutoff_hz(top) < 11_000.0);
        assert_eq!(cutoff_word_ratio(f32::NAN, None), 1.0);
    }
}
