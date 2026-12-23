//! The firmware tables the B3 key increments are computed from: the key taper (`b3_key_taper.rs`)
//! and the percussion key weights (`b3_perc_weights.rs`). Both are read from the user's own OS
//! update file with the rest of the B3 stage image (D128); the repository holds only the window
//! positions (`b3-fw-keys.csv`).
//!
//! VERIFIED (`docs/research/organ-dry-gap-by-model.md`): for keys 24..=108 and the nine footages,
//! the ARM key-down adds `taper * 127 / 2^19` to a window 1 word and a quarter of it to the step
//! `S`; its percussion item adds `percussion * 127 / 2^19` to window 2. Both are bit exact with
//! the former captured values.

use super::b3_key_taper::B3KeyTaper;
use super::b3_perc_weights;

/// Step of `S` per unit of window 1 weight.
///
/// VERIFIED: exact in all 765 (key, footage) cells of the model 0 capture.
const STEP_PER_WEIGHT: f32 = 0.25;

/// Both tables of one OS update file.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::organ) struct KeyTables {
    taper: B3KeyTaper,
    /// Key x harmonic (2nd, 3rd).
    perc: Box<[u8]>,
}

// no derive: a debug dump must not print firmware table bytes
impl std::fmt::Debug for KeyTables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyTables")
    }
}

impl KeyTables {
    /// Reads both tables from an unpacked `bank0_CODE`.
    pub(in crate::organ) fn from_code(code: &[u8]) -> Result<Self, String> {
        Ok(Self {
            taper: B3KeyTaper::from_code(code)?,
            perc: b3_perc_weights::table(code)?,
        })
    }

    /// Window 1 increment of `footage` for `key` with its drawbar at 8, and its step of `S`.
    pub(super) fn drawbar(&self, key: usize, footage: usize) -> (f32, f32) {
        let w = self.taper.weight(key as i32, footage);
        (w, w * STEP_PER_WEIGHT)
    }

    /// Window 2 increment of `key`, for the 2nd or the 3rd harmonic. The table value alone: which
    /// word takes it, if any, is the caller's.
    pub(super) fn percussion(&self, key: usize, third: bool) -> f32 {
        let value = self.perc.get(2 * key + usize::from(third));
        f32::from(value.copied().unwrap_or(0)) * b3_perc_weights::UNIT
    }

    /// Made up tables (no firmware values) for tests of the key state.
    #[cfg(test)]
    pub(in crate::organ) fn synthetic() -> Self {
        let taper: Vec<u8> = (0..128 * 9).map(|i| 1 + (i % 251) as u8).collect();
        Self {
            taper: B3KeyTaper::new(&taper),
            perc: (0..128).flat_map(|_| [100u8, 50]).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_a_quarter_of_the_window_weight() {
        let t = KeyTables::synthetic();
        let (w, step) = t.drawbar(0, 0);
        assert_eq!((w, step), (127.0 / 524_288.0, w / 4.0));
    }

    #[test]
    fn percussion_reads_key_by_harmonic_and_is_zero_past_the_table() {
        let t = KeyTables::synthetic();
        assert_eq!(t.percussion(60, false), 100.0 * b3_perc_weights::UNIT);
        assert_eq!(t.percussion(60, true), 50.0 * b3_perc_weights::UNIT);
        assert_eq!(t.percussion(128, false), 0.0);
    }

    #[test]
    fn a_foreign_image_is_rejected() {
        assert!(KeyTables::from_code(&vec![0; 0x30_0000]).is_err());
        assert_eq!(format!("{:?}", KeyTables::synthetic()), "KeyTables");
    }
}
