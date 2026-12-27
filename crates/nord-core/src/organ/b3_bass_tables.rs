//! Constant tables of the ARM's B3 Bass key routines, read from `bank0_CODE` of the user's own OS
//! update file at setup time (D128: nothing of them is stored here).
//!
//! Research: `docs/research/organ-bass-allocator.md` s2. The tables are found by content hash, so
//! another OS version that moved them still loads (v1.66 and v1.68 hold the same bytes).

use crate::dsp_image::locate_tables;

/// Wheels of the generator.
pub(super) const WHEELS: usize = 103;
/// Partials of one item call, also the columns of the contact delay table.
pub(super) const ITEM_PARTIALS: usize = 9;
/// Rows of the contact delay table (one per item key-down call, modulo).
pub(super) const CONTACT_ROWS: usize = 17;
const CURVE: usize = 100;
const SOFT_SEGMENTS: usize = 15;
pub(super) const ATTACK_ENTRIES: usize = 7;
pub(super) const RELEASE_ENTRIES: usize = 15;
/// Source wheels and destination wheels (24..102) of the tonewheel leakage matrix.
///
/// VERIFIED: the row stride and row count of the routine `0xC00BD9E0` (research s5); with them
/// every write equals the ARM's (`tools/arm_bass_alloc_oracle.py --leak --mode 1|2`).
pub(super) const LEAK_ROWS: usize = 103;
pub(super) const LEAK_COLUMNS: usize = 79;
/// Keys and partials of the taper table: key 24 is row 0, one `u32` per partial.
pub(super) const TAPER_KEYS: usize = 85;
pub(super) const TAPER_PARTIALS: usize = 8;

/// `(v1.66 byte offset in bank0_CODE, length, FNV-1a style rolling hash)` of each table, in the
/// order [`AllocTables::read`] uses them.
///
/// VERIFIED: with the bytes at these offsets (OS v1.66, address - `0xC0000000`) the key routines
/// write what the ARM writes (`b3_bass_alloc` goldens, research s2); the hashes are fingerprints
/// of those bytes, each table is found at its offset in v1.66 or `+0x368` later in v1.68
/// (`tests::the_tables_lie_at_their_hinted_offsets`). The ninth
/// is the matrix of the leakage routine `0xC00BD9E0` (research s5). The tenth is the partial
/// taper of keys 24..=108 (table of 32 byte rows from key 0 at `0x27E9DC`), checked by
/// `b3_bass_partials::tests::the_tapers_of_the_file_give_the_captured_weights`.
const LOCATE: [(u32, usize, u64); 10] = [
    (0x27_B7FC, 2 * WHEELS, 0xc2a8_7b0b_e0ed_b729),
    (
        0x27_B940,
        4 * CONTACT_ROWS * ITEM_PARTIALS,
        0x2ecd_1dbc_a2f5_ef3f,
    ),
    (0x2B_048C, 4 * ITEM_PARTIALS, 0xdeb7_5112_bd13_dfb4),
    (0x2B_04D4, CURVE, 0x36ef_cbed_94ba_aec9),
    (0x2B_0004, 8 * SOFT_SEGMENTS, 0x2c33_2629_f453_8302),
    (0x2A_82A0, 20 * ATTACK_ENTRIES, 0x88fa_0efd_a848_1436),
    (0x2A_832C, 20 * RELEASE_ENTRIES, 0xc3fd_82a0_6cdf_4f46),
    (0x2A_84F0, 40, 0x6fe7_79ca_a05d_1a33),
    (0x2B_114C, LEAK_ROWS * LEAK_COLUMNS, 0x8be3_5d1f_60fd_ced8),
    (
        0x27_ECDC,
        4 * TAPER_KEYS * TAPER_PARTIALS,
        0x8f42_5e88_9251_f3e1,
    ),
];

/// One envelope entry: table offset, length in ticks, byte mask, level scale index, shift.
pub(super) type Entry = [u32; 5];

/// The tables the allocator reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AllocTables {
    /// Generator weight factors of each wheel.
    pub(super) c: [u8; WHEELS],
    pub(super) b: [u8; WHEELS],
    /// Generator weight curve over the number of held writes of a wheel.
    pub(super) curve: [u8; CURVE],
    /// Contact delay of the partials of one item call, in ticks of 24 kHz.
    pub(super) contact: [[u32; ITEM_PARTIALS]; CONTACT_ROWS],
    pub(super) release_delay: [u32; ITEM_PARTIALS],
    /// Segments of the output gain soft clip.
    pub(super) soft_shift: [i32; SOFT_SEGMENTS],
    pub(super) soft_base: [u32; SOFT_SEGMENTS],
    pub(super) attack: [Entry; ATTACK_ENTRIES],
    pub(super) release: [Entry; RELEASE_ENTRIES],
    pub(super) level_scale: [u32; 10],
    /// Tonewheel leakage matrix, one row of destination wheels (from wheel 24) per source wheel.
    pub(super) leak: Vec<u8>,
    /// Taper byte of each partial of each key from 24, the factor of its window weight.
    pub(super) taper: [[u8; TAPER_PARTIALS]; TAPER_KEYS],
}

fn word(code: &[u8], at: usize) -> u32 {
    code.get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl AllocTables {
    /// The tables of `code` (`bank0_CODE`), an error when one is missing.
    pub(super) fn read(code: &[u8]) -> Result<Self, String> {
        let at = locate_tables(code, &LOCATE)?;
        Ok(Self::at(code, &at))
    }

    /// The tables at the byte offsets `at` (the order of [`LOCATE`]); words outside `code` are 0.
    pub(super) fn at(code: &[u8], at: &[usize]) -> Self {
        let byte = |i: usize| code.get(i).copied().unwrap_or(0);
        let entry =
            |base: usize, i: usize| std::array::from_fn(|k| word(code, base + 20 * i + 4 * k));
        Self {
            c: std::array::from_fn(|w| byte(at[0] + 2 * w)),
            b: std::array::from_fn(|w| byte(at[0] + 2 * w + 1)),
            contact: std::array::from_fn(|r| {
                std::array::from_fn(|k| word(code, at[1] + 4 * (ITEM_PARTIALS * r + k)))
            }),
            release_delay: std::array::from_fn(|k| word(code, at[2] + 4 * k)),
            curve: std::array::from_fn(|n| byte(at[3] + n)),
            soft_shift: std::array::from_fn(|s| word(code, at[4] + 4 * s) as i32),
            soft_base: std::array::from_fn(|s| word(code, at[4] + 4 * (SOFT_SEGMENTS + s))),
            attack: std::array::from_fn(|i| entry(at[5], i)),
            release: std::array::from_fn(|i| entry(at[6], i)),
            level_scale: std::array::from_fn(|k| word(code, at[7] + 4 * k)),
            leak: (0..LEAK_ROWS * LEAK_COLUMNS)
                .map(|i| byte(at[8] + i))
                .collect(),
            taper: std::array::from_fn(|k| {
                std::array::from_fn(|p| byte(at[9] + 4 * (TAPER_PARTIALS * k + p)))
            }),
        }
    }

    /// Small made up tables for the tests that run without a firmware file. No table here may
    /// equal the firmware's (D128).
    #[cfg(test)]
    pub(super) fn synthetic() -> Self {
        Self {
            c: [200; WHEELS],
            b: [50; WHEELS],
            curve: std::array::from_fn(|n| 60 + n.min(40) as u8),
            contact: std::array::from_fn(|_| std::array::from_fn(|k| 40 * k as u32)),
            release_delay: std::array::from_fn(|k| 23 * k as u32 + 5),
            soft_shift: [-2; SOFT_SEGMENTS],
            soft_base: std::array::from_fn(|s| (s as u32) << 21),
            attack: std::array::from_fn(|i| [0, 70 + i as u32, 0x7F, 3, 0]),
            release: std::array::from_fn(|i| [0, 10 + i as u32, 0x7F00, 3, 8]),
            level_scale: [0, 600, 500, 400, 384, 320, 300, 290, 280, 270],
            leak: vec![16; LEAK_ROWS * LEAK_COLUMNS],
            taper: std::array::from_fn(|k| {
                std::array::from_fn(|p| 20 + ((k / 12 + 3 * p) % 40) as u8)
            }),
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
    fn the_tables_are_read_from_their_offsets() {
        let mut code = vec![0u8; 0x3000];
        code[0x10] = 7; // c of wheel 0
        code[0x11] = 9; // b of wheel 0
        code[0x200 + 4 * (ITEM_PARTIALS + 2)] = 5; // contact row 1, partial 2
        code[0x500 + 20 + 4] = 75; // attack entry 1, length
        code[0x900 + LEAK_COLUMNS + 3] = 11; // source wheel 1, destination wheel 27
        code[0x2900 + 4 * (TAPER_PARTIALS + 3)] = 13; // key 25, partial 3
        let at = [
            0x10, 0x200, 0x600, 0x680, 0x700, 0x500, 0x300, 0x780, 0x900, 0x2900,
        ];
        let t = AllocTables::at(&code, &at);
        assert_eq!((t.c[0], t.b[0]), (7, 9));
        assert_eq!(t.contact[1][2], 5);
        assert_eq!(t.attack[1][1], 75);
        assert_eq!(t.leak[LEAK_COLUMNS + 3], 11);
        assert_eq!(t.taper[1][3], 13);
    }

    #[test]
    fn a_file_without_the_tables_is_rejected() {
        assert!(AllocTables::read(&vec![0u8; 0x1000]).is_err());
    }
}
