//! The constant tables the B3 key routines add to the Bass ones ([`super::b3_bass_tables`]), read
//! from `bank0_CODE` of the user's own OS update file at setup time (D128: nothing of them is
//! stored here).
//!
//! Research: `docs/research/organ-b3-voice-alloc.md` s2.

use super::b3_bass_tables::{CONTACT_ROWS, ITEM_PARTIALS};
use crate::dsp_image::locate_tables;

/// Segments of the percussion output gain soft clip.
///
/// VERIFIED: 15 shifts and 15 bases at `0xC02AFF88` (v1.66), checked by
/// `the_fixed_script_writes_what_the_arm_writes`.
pub(super) const PERC_SEGMENTS: usize = 15;

/// `(v1.66 byte offset in bank0_CODE, length, rolling hash)` of each table.
///
/// VERIFIED: offsets = the literal pools of `0xC00BF890` (order) and `0xC00BAAE4` (percussion
/// gain), OS v1.66, address - `0xC0000000`; the hashes are fingerprints of those bytes, found by
/// content in v1.68 too (`b3_key_alloc_tests.rs`, golden run with that file). ASSUMED: other OS
/// versions (a changed table is not found and the record path stays).
/// Check: `the_arm_tables_are_found_in_both_os_versions`.
const LOCATE: [(u32, usize, u64); 2] = [
    (
        0x2B_0EE8,
        4 * CONTACT_ROWS * ITEM_PARTIALS,
        0x8152_9b56_3ad9_36ac,
    ),
    (0x2A_FF88, 8 * PERC_SEGMENTS, 0xba0d_5d0c_87d0_f8e1),
];

/// The tables the B3 allocator reads besides [`super::b3_bass_tables::AllocTables`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KeyAllocTables {
    /// Order of the nine drawbar partials of a key-down, one row per item call (modulo).
    pub(super) order: [[u8; ITEM_PARTIALS]; CONTACT_ROWS],
    pub(super) perc_shift: [i32; PERC_SEGMENTS],
    pub(super) perc_base: [u32; PERC_SEGMENTS],
}

fn word(code: &[u8], at: usize) -> u32 {
    code.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl KeyAllocTables {
    /// The tables of `code` (`bank0_CODE`), an error when one is missing.
    pub(super) fn read(code: &[u8]) -> Result<Self, String> {
        let at = locate_tables(code, &LOCATE)?;
        Ok(Self::at(code, at[0], at[1]))
    }

    /// The tables at two byte offsets; an order entry past the partials is clamped to the last.
    fn at(code: &[u8], order: usize, gain: usize) -> Self {
        Self {
            order: std::array::from_fn(|r| {
                std::array::from_fn(|k| {
                    let v = word(code, order + 4 * (ITEM_PARTIALS * r + k));
                    v.min(ITEM_PARTIALS as u32 - 1) as u8
                })
            }),
            perc_shift: std::array::from_fn(|s| word(code, gain + 4 * s) as i32),
            perc_base: std::array::from_fn(|s| word(code, gain + 4 * (PERC_SEGMENTS + s))),
        }
    }

    /// Made up tables (none equals the firmware's, D128) for tests without a firmware file.
    #[cfg(test)]
    pub(super) fn synthetic() -> Self {
        Self {
            order: std::array::from_fn(|r| {
                std::array::from_fn(|k| ((r + k) % ITEM_PARTIALS) as u8)
            }),
            perc_shift: [-3; PERC_SEGMENTS],
            perc_base: std::array::from_fn(|s| (s as u32) << 19),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every table lies at its hinted offset (`+0x368` in v1.68). Needs the OS update file.
    #[test]
    fn the_tables_lie_at_their_hinted_offsets() {
        let Some(code) = crate::organ::b3_bass_fw::real_bank0() else {
            return;
        };
        let at = locate_tables(&code, &LOCATE).unwrap();
        for ((hint, _, _), at) in LOCATE.iter().zip(at) {
            assert!(
                [0, 0x368].contains(&(at - *hint as usize)),
                "{hint:x} {at:x}"
            );
        }
    }

    #[test]
    fn the_tables_are_read_from_their_offsets_and_the_order_is_bounded() {
        let mut code = vec![0u8; 0x400];
        code[4 * (ITEM_PARTIALS + 1)] = 7; // row 1, position 1
        code[4] = 200; // row 0, position 1: not a partial
        code[0x300 + 4] = 3; // shift of segment 1
        code[0x300 + 4 * PERC_SEGMENTS + 8] = 5; // base of segment 2
        let t = KeyAllocTables::at(&code, 0, 0x300);
        assert_eq!((t.order[1][1], t.order[0][1]), (7, 8));
        assert_eq!((t.perc_shift[1], t.perc_base[2]), (3, 5));
    }

    #[test]
    fn a_file_without_the_tables_is_rejected() {
        assert!(KeyAllocTables::read(&vec![0u8; 0x1000]).is_err());
    }
}
