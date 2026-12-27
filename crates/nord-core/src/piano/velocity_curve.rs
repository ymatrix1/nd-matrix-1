//! Velocity position and stroke selection of the hardware piano (opt-in, not in the default render).
//!
//! Evidence: `docs/research/piano-sound-load.md` section 8 (firmware run of `tools/arm_piano_load.py`
//! plus disassembly of `0xC00D2024..0xC00D2088`, `0xC00AA6A4..0xC00AA6BC`, `0xC00A2A54`). A MIDI
//! velocity `v` (1..=127) goes through two firmware tables before the level law of
//! [`super::velocity_level`] applies:
//!
//! 1. `r8 = s16[v + 768]` of the firmware velocity-curve table (`0xC02B3140`, 8 curves of 128
//!    entries; curve 6 is the one in force in the default program: `r8(1) = 17`, `r8(64) = 203`,
//!    `r8(127) = 656`).
//! 2. `T = byte[r8]` of velocity curve 11 (`0xC0532664 + 11 * 1024`): the velocity position, 200 at
//!    `v = 1`, 78 at `v = 64`, 0 from `v = 121`.
//!
//! [`T_BY_VELOCITY`] is the composition `T(v)` as a derived list (127 bytes; the two firmware
//! tables themselves are not copied). `X = clamp(d + (((128 - c) * T) >> 7), 0, 249)` with
//! `(c, d) = (0x13, 0)` reproduces all 79 swept `X` values of [`super::velocity_level::X_SWEEP`]
//! exactly. The stroke record of a key is the one with the largest threshold not above `T` in the
//! key's `(record, threshold)` list ([`select_stroke`]) and its level offset is the big-endian
//! halfword at `+0x34` of the 118-byte `.npno` stroke record ([`record_level_offset`], VERIFIED: the
//! level words of ARM note-on runs come out of it, `npno_level`).

/// `T(v)` for `v = 1..=127` (index `v - 1`). VERIFIED: composed from the two firmware tables above.
/// Checked by `tests::the_positions_are_the_two_arm_tables_composed`.
pub const T_BY_VELOCITY: [u8; 127] = [
    200, 200, 196, 194, 191, 189, 186, 184, 181, 178, 177, 174, 172, 169, 168, 165, 163, 161, 159,
    157, 155, 153, 151, 148, 146, 144, 143, 140, 139, 137, 135, 132, 131, 129, 127, 125, 123, 122,
    120, 118, 116, 114, 113, 111, 109, 107, 106, 104, 102, 101, 99, 97, 96, 94, 92, 91, 89, 87, 86,
    84, 83, 81, 80, 78, 77, 75, 74, 72, 71, 69, 68, 66, 65, 63, 62, 60, 59, 57, 56, 54, 53, 51, 50,
    49, 47, 46, 45, 43, 42, 40, 39, 38, 36, 35, 34, 32, 31, 30, 28, 27, 26, 24, 23, 22, 20, 19, 18,
    17, 15, 14, 13, 11, 10, 9, 8, 7, 5, 4, 3, 2, 0, 0, 0, 0, 0, 0, 0,
];

/// Slope byte `c` of the zone used by the default program (`0xC02A1208 + 0xB80 + 2 * zone`).
pub const ZONE_C: i32 = 0x13;
/// Offset byte `d` of the same zone.
pub const ZONE_D: i32 = 0;
/// `(c, d)` pairs of Dyn Comp Off, 1, 2 and 3 in the X law (Off is `(ZONE_C, ZONE_D)`). EMPIRICAL:
/// ARM runs of OS v1.66 with a one-off script that is not committed, 52 of 52 level calls of Velvet
/// Grand note 60 (13 velocities, 4 settings), the same pairs for all 38 factory sounds (D1293).
pub const DYN_COMP_PAIRS: [(i32, i32); 4] = [(ZONE_C, ZONE_D), (38, 5), (57, 10), (76, 15)];
/// Upper clamp of `X` (`0xF9`).
pub const X_MAX: i32 = 0xF9;
/// Offset of the level halfword inside a 118-byte `.npno` stroke record.
pub const RECORD_LEVEL_OFFSET: usize = 0x34;

/// Velocity position `T` of a MIDI velocity (clamped to `1..=127`).
pub fn velocity_position(velocity: u8) -> u8 {
    T_BY_VELOCITY[usize::from(velocity.clamp(1, 127)) - 1]
}

/// `X` from the curve tables: `clamp(d + (((128 - c) * T) >> 7), 0, 249)`.
pub fn x_from_curve(velocity: u8) -> i16 {
    x_from_position(velocity_position(velocity))
}

/// `X` of a velocity position `t` (any Touch curve, [`super::touch_curve`]).
pub fn x_from_position(t: u8) -> i16 {
    x_from_position_dyn(t, 0)
}

/// [`x_from_position`] under Dyn Comp `0..=3` (firmware law, opt-in
/// `PianoLayer::firmware_dyn_comp_law`).
pub fn x_from_position_dyn(t: u8, dyn_comp: u8) -> i16 {
    let (c, d) = DYN_COMP_PAIRS[usize::from(dyn_comp.min(3))];
    let x = (d + (((128 - c) * i32::from(t)) >> 7)).clamp(0, X_MAX);
    i16::try_from(x).unwrap_or(0)
}

/// Level offset `rec[0x5E]` of a stroke: the big-endian halfword at `+0x34` of the `.npno` stroke
/// record (`None` when the slice is too short).
pub fn record_level_offset(record: &[u8]) -> Option<i16> {
    let bytes = record.get(RECORD_LEVEL_OFFSET..RECORD_LEVEL_OFFSET + 2)?;
    Some(i16::from_be_bytes([bytes[0], bytes[1]]))
}

/// Record of a key's `(record index, threshold)` list for velocity position `position`: the entry
/// with the largest threshold not above it (the first entry when none qualifies). VERIFIED for the
/// Clavinet D6 note 60 list against 65 firmware runs; the thresholds are firmware (loader) values,
/// not derived from the file (they run about 8 below the file's halfword at `+4`, see the note).
/// Checked by `tests::clavinet_selection_matches_the_swept_strokes`.
pub fn select_stroke(list: &[(u16, u16)], position: u8) -> Option<u16> {
    let mut chosen = list.first()?.0;
    for &(record, threshold) in list {
        if threshold <= u16::from(position) {
            chosen = record;
        }
    }
    Some(chosen)
}

#[cfg(test)]
mod tests {
    use super::super::velocity_level::{stroke_at, CLAVINET_D6_STROKES, X_SWEEP};
    use super::*;

    #[test]
    fn curve_tables_reproduce_every_swept_x() {
        for &(velocity, x) in &X_SWEEP {
            assert_eq!(x_from_curve(velocity), x, "velocity {velocity}");
        }
    }

    /// X of velocities 10, 40, 64, 90, 110, 127 as the ARM level calls read them (D1293).
    #[test]
    fn dyn_comp_moves_x_as_the_arm_does() {
        let want: [[i16; 6]; 4] = [
            [151, 100, 66, 34, 11, 0],
            [130, 87, 59, 33, 14, 5],
            [108, 75, 53, 32, 17, 10],
            [87, 62, 46, 31, 20, 15],
        ];
        for (dyn_comp, row) in (0u8..).zip(want) {
            for (velocity, x) in [10, 40, 64, 90, 110, 127].into_iter().zip(row) {
                let got = x_from_position_dyn(velocity_position(velocity), dyn_comp);
                assert_eq!(got, x, "Dyn Comp {dyn_comp} velocity {velocity}");
            }
        }
    }

    #[test]
    fn velocity_position_anchors() {
        assert_eq!(velocity_position(1), 200);
        assert_eq!(velocity_position(64), 78);
        assert_eq!(velocity_position(127), 0);
        assert_eq!(velocity_position(0), 200, "clamped to 1");
        assert_eq!(velocity_position(200), 0, "clamped to 127");
    }

    #[test]
    fn position_is_non_increasing() {
        assert!(T_BY_VELOCITY.windows(2).all(|w| w[0] >= w[1]));
    }

    #[test]
    fn record_offset_is_the_big_endian_halfword_at_0x34() {
        let mut record = [0u8; 118];
        record[0x34] = 0x00;
        record[0x35] = 0x4B;
        assert_eq!(record_level_offset(&record), Some(75));
        record[0x34] = 0xFF;
        record[0x35] = 0xF6;
        assert_eq!(record_level_offset(&record), Some(-10));
        assert_eq!(record_level_offset(&record[..0x35]), None);
    }

    /// Clavinet D6, root key 60: list `(21, 0) (22, 16) (23, 46)`, record offsets 66 / 56 / 36.
    #[test]
    fn clavinet_selection_matches_the_swept_strokes() {
        let list = [(21, 0), (22, 16), (23, 46)];
        let offset = |record: u16| match record {
            21 => 66,
            22 => 56,
            _ => 36,
        };
        for &(velocity, _) in &X_SWEEP {
            let record = select_stroke(&list, velocity_position(velocity)).unwrap();
            assert_eq!(
                offset(record),
                stroke_at(&CLAVINET_D6_STROKES, velocity),
                "velocity {velocity}"
            );
        }
    }

    #[test]
    fn selection_edge_cases() {
        assert_eq!(select_stroke(&[], 10), None);
        assert_eq!(select_stroke(&[(5, 20), (6, 40)], 3), Some(5));
        assert_eq!(select_stroke(&[(5, 20), (6, 40)], 40), Some(6));
    }

    /// `T(v) = byte[0xC0532664 + 11 * 1024 + r8(v)]`, `r8 = s16[0xC02B3140 + 2 (v + 768)]`. Skips without the v1.66 update file.
    #[test]
    fn the_positions_are_the_two_arm_tables_composed() {
        use crate::dsp_image::test_matrix::with_v166_code;
        with_v166_code(|code| {
            for (i, &ours) in T_BY_VELOCITY.iter().enumerate() {
                let r8 = 0x2B_3140 + 2 * (i + 1 + 768);
                let r8 = usize::from(u16::from_le_bytes([code[r8], code[r8 + 1]]));
                assert_eq!(code[0x53_2664 + 11 * 1024 + r8], ours, "v {}", i + 1);
            }
        });
    }
}
