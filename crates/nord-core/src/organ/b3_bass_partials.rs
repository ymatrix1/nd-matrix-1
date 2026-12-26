//! Partials and drawbar levels of the B3 Bass keys: which wheel and window word each partial of a
//! key writes (`bass-real-keys.csv`, positions of our ARM runs, `tools/arm_bass_real_capture.py`)
//! and the ARM's level law. The taper bytes of the partials come from the user's OS update file
//! ([`super::b3_bass_tables`], D128).
//!
//! Research: `docs/research/organ-bass-real-path.md`.

use super::b3_bass_tables::{TAPER_KEYS, TAPER_PARTIALS};
use super::drawbar::FIRMWARE_DRAWBAR_CURVE;

pub(super) const KEYS_CSV: &str = include_str!("../../../../docs/research/data/bass-real-keys.csv");

/// Keys with partials.
pub(super) const FIRST_KEY: usize = 24;
pub(super) const KEY_COUNT: usize = TAPER_KEYS;
/// Partials of a key: two of the 16' item, six of the 8' item.
pub(super) const PARTIALS: usize = TAPER_PARTIALS;
/// Entries of the level array of each item.
pub(super) const ENTRIES: [usize; 2] = [2, 6];
/// The captured CSV numbers its wheels this much above the ARM.
const CSV_WHEEL: usize = 12;

/// `(16' factor, 8' factor)` of the level of each entry.
///
/// VERIFIED: the float literals of the ARM level update `0xC00BDC2C` (OS v1.66, `bank0_CODE`);
/// all 648 levels of the 81 drawbar pairs equal the captured ARM levels
/// (`tests::the_levels_of_every_drawbar_pair_are_the_arm_levels` pins them; the capture
/// `bass-real-levels.csv` is in git history, commit `916958cd`).
/// `tools/arm_bass_alloc_oracle.py --drawbars` re-runs the ARM for 3 of the pairs only.
const LEVEL_FACTORS: [(f32, f32); PARTIALS] = [
    (0.55, 0.0),
    (0.7, 0.0),
    (0.35, 0.75),
    (0.28, 0.6),
    (0.0, 1.1),
    (0.0, 0.84),
    (0.0, 0.53),
    (0.0, 0.35),
];

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Partial {
    pub(super) item: u8,
    pub(super) entry: u8,
    pub(super) wheel: u8,
    pub(super) taper: u8,
}

/// Level of the flat entry (`0..2` item 0, `2..8` item 1) at the drawbar positions `0..=8`: each
/// drawbar part is truncated on its own, as the ARM does.
pub(super) fn level(entry: usize, sixteen: usize, eight: usize) -> u32 {
    let part = |position: usize, factor: f32| {
        (f32::from(FIRMWARE_DRAWBAR_CURVE[position]) * factor) as u32
    };
    let (a, b) = LEVEL_FACTORS[entry];
    part(sixteen, a) + part(eight, b)
}

/// Partials of every key: the positions of [`KEYS_CSV`] with the taper bytes `taper`.
pub(super) fn parse_keys(taper: &[[u8; PARTIALS]; KEY_COUNT]) -> Vec<[Partial; PARTIALS]> {
    let mut keys = vec![[Partial::default(); PARTIALS]; KEY_COUNT];
    for line in KEYS_CSV.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let num = |i: usize| f.get(i).and_then(|v| v.parse::<usize>().ok());
        let (Some(key), Some(flat), Some(wheel), Some(window)) = (num(0), num(1), num(2), num(3))
        else {
            continue;
        };
        let item = window - 1;
        keys[key - FIRST_KEY][flat] = Partial {
            item: item as u8,
            entry: (flat - ENTRIES[0] * item) as u8,
            wheel: (wheel - CSV_WHEEL) as u8,
            taper: taper[key - FIRST_KEY][flat],
        };
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firmware_setting::fnv1a64;

    /// The repository holds positions only: the taper and weight words stay in the user's file.
    #[test]
    fn the_positions_file_holds_no_values() {
        assert_eq!(
            KEYS_CSV.lines().next(),
            Some("key,entry,wheel,window,index")
        );
        for line in KEYS_CSV.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            assert_eq!(f.len(), 5, "{line}");
            assert!(f.iter().all(|v| v.parse::<u32>().is_ok()), "{line}");
        }
    }

    #[test]
    fn every_key_has_two_and_six_partials() {
        let keys = parse_keys(&[[1; PARTIALS]; KEY_COUNT]);
        for partials in &keys {
            let items: Vec<u8> = partials.iter().map(|p| p.item).collect();
            assert_eq!(items, [0, 0, 1, 1, 1, 1, 1, 1]);
        }
        assert_eq!(keys[12][0].wheel, 12);
    }

    #[test]
    fn the_levels_of_every_drawbar_pair_are_the_arm_levels() {
        let mut bytes = Vec::new();
        for sixteen in 0..9 {
            for eight in 0..9 {
                for entry in 0..PARTIALS {
                    bytes.extend(level(entry, sixteen, eight).to_le_bytes());
                }
            }
        }
        // check value of the 648 captured levels
        assert_eq!(fnv1a64(&bytes), 0xe4ae_6930_fb2f_6cf2);
        assert!((0..PARTIALS).all(|i| level(i, 0, 0) == 0));
    }

    /// The captured 8/8 window weights (`16 x taper x level`, `2^-23`) from the tapers of the
    /// file, checked against a hash of the former captured words. Needs the OS update file.
    #[test]
    fn the_tapers_of_the_file_give_the_captured_weights() {
        let Some(image) = crate::organ::b3_bass_fw::real_image() else {
            return;
        };
        let keys = parse_keys(&image.alloc.taper);
        let mut bytes = Vec::new();
        for partials in &keys {
            for (flat, p) in partials.iter().enumerate() {
                let fixed = 16 * u32::from(p.taper) * level(flat, 8, 8);
                bytes.extend((fixed as f32 / 8_388_608.0).to_bits().to_le_bytes());
            }
        }
        assert_eq!(fnv1a64(&bytes), 0xad0c_cf97_1be5_3f5b);
    }
}
