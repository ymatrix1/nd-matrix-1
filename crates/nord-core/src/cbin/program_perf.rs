//! Performance switches a program stores: KB Hold and pitch stick (`Edt_*_kPStickEnable`,
//! `Edt_Syn_kPitchStickRange`, `Edt_SynCom_kKbdHoldEnableCommon`, `Edt_Syn_kKbdHoldEnableLayer`).
//!
//! Read-only (the section `pack`s keep the stored bits). Spec:
//! `docs/specs/cbin-and-presets.md`, evidence `docs/research/program-performance.md`.

use serde::{Deserialize, Serialize};

use super::bitstream::BitReader;
use super::container::CbinError;

/// Payload byte offset of the organ, piano and synth sections.
pub(super) const ORGAN: usize = 45;
pub(super) const PIANO: usize = 180;
pub(super) const SYNTH: usize = 327;

/// VERIFIED: the firmware recall holds the value read at these bits for the programs of
/// `docs/research/data/program-performance-recall.json` (`tools/arm_program_perf.py`). The layout
/// is the `Buffer_kOrgCom` / `kPno` / `kSynCom` / `kSynLay` field order of `bank0_CODE.bin` with the
/// widths of `arm-edit-params.csv`.
pub(super) const ORGAN_PSTICK_BIT: usize = 76;
pub(super) const PIANO_PSTICK_BITS: [usize; 2] = [104 + 16, 200 + 16];
pub(super) const SYNTH_HOLD_COMMON_BIT: usize = 207;
pub(super) const SYNTH_BLOCKS: [usize; 3] = [248, 656, 1064];
pub(super) const BLOCK_PSTICK: usize = 66;
pub(super) const BLOCK_RANGE: usize = 67;
pub(super) const BLOCK_HOLD: usize = 134;

/// The stored switches, layer order A, B (, C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceFlags {
    /// Organ PSTICK (one switch for both organ layers).
    pub organ_pstick: bool,
    pub piano_pstick: [bool; 2],
    pub synth_pstick: [bool; 3],
    /// Index into the firmware range list (`engine::PSTICK_RANGE_LIST`), 0..=9.
    pub synth_range_index: [u8; 3],
    /// KB Hold is on for the program.
    pub kb_hold: bool,
    /// The Synth layer follows KB Hold.
    pub synth_hold_layer: [bool; 3],
}

impl Default for PerformanceFlags {
    /// The firmware defaults (`arm-edit-params.csv`, VERIFIED): Synth PSTICK on with range index 1,
    /// Synth layers follow KB Hold, everything else off.
    /// Checked by `tests::defaults_are_the_firmware_edit_table_defaults`.
    fn default() -> Self {
        Self {
            organ_pstick: false,
            piano_pstick: [false; 2],
            synth_pstick: [true; 3],
            synth_range_index: [1; 3],
            kb_hold: false,
            synth_hold_layer: [true; 3],
        }
    }
}

impl PerformanceFlags {
    /// Reads the switches from an 820-byte program payload.
    pub fn read(payload: &[u8]) -> Result<Self, CbinError> {
        let mut r = BitReader::new(payload);
        let mut bits = |byte: usize, bit: usize, width: usize| -> Result<u32, CbinError> {
            r.set_bit_pos(byte * 8 + bit)?;
            r.read_bits(width)
        };
        let mut out = Self {
            organ_pstick: bits(ORGAN, ORGAN_PSTICK_BIT, 1)? == 1,
            kb_hold: bits(SYNTH, SYNTH_HOLD_COMMON_BIT, 1)? == 1,
            ..Self::default()
        };
        for (flag, bit) in out.piano_pstick.iter_mut().zip(PIANO_PSTICK_BITS) {
            *flag = bits(PIANO, bit, 1)? == 1;
        }
        for (i, block) in SYNTH_BLOCKS.into_iter().enumerate() {
            out.synth_pstick[i] = bits(SYNTH, block + BLOCK_PSTICK, 1)? == 1;
            out.synth_range_index[i] = bits(SYNTH, block + BLOCK_RANGE, 4)?.min(9) as u8;
            out.synth_hold_layer[i] = bits(SYNTH, block + BLOCK_HOLD, 1)? == 1;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(payload: &mut [u8], byte: usize, bit: usize) {
        let i = byte * 8 + bit;
        payload[i / 8] |= 0x80 >> (i % 8);
    }

    #[test]
    fn each_switch_is_read_from_its_own_bit() {
        let mut p = vec![0u8; 820];
        let blank = PerformanceFlags::read(&p).unwrap();
        assert_eq!(blank.synth_pstick, [false; 3]);
        assert!(!blank.organ_pstick && !blank.kb_hold);
        set(&mut p, ORGAN, 76);
        set(&mut p, PIANO, 216);
        set(&mut p, SYNTH, 207);
        set(&mut p, SYNTH, 656 + 66);
        set(&mut p, SYNTH, 1064 + 134);
        // range index 8 (-12 semitones) on layer A
        set(&mut p, SYNTH, 248 + 67);
        let f = PerformanceFlags::read(&p).unwrap();
        assert!(f.organ_pstick && f.kb_hold);
        assert_eq!(f.piano_pstick, [false, true]);
        assert_eq!(f.synth_pstick, [false, true, false]);
        assert_eq!(f.synth_range_index, [8, 0, 0]);
        assert_eq!(f.synth_hold_layer, [false, false, true]);
    }

    #[test]
    fn a_range_word_past_the_list_is_clamped() {
        let mut p = vec![0u8; 820];
        for k in 0..4 {
            set(&mut p, SYNTH, 248 + 67 + k);
        }
        assert_eq!(PerformanceFlags::read(&p).unwrap().synth_range_index[0], 9);
    }

    #[test]
    fn a_short_payload_is_an_error() {
        assert!(PerformanceFlags::read(&[0u8; 100]).is_err());
    }

    /// The defaults are the `default` column of the firmware edit table.
    #[test]
    fn defaults_are_the_firmware_edit_table_defaults() {
        let csv = include_str!("../../../../docs/research/arm-edit-params.csv");
        let default = |name: &str| -> u8 {
            let row = csv
                .lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .find(|c| c.len() > 6 && c[3] == name)
                .unwrap_or_else(|| panic!("{name}"));
            row[6].parse().unwrap()
        };
        let d = PerformanceFlags::default();
        let on = |name: &str| default(name) != 0;
        assert_eq!(d.organ_pstick, on("Edt_OrgCom_kOrgPStickEnable"));
        assert_eq!(d.piano_pstick, [on("Edt_Pno_kPStickEnable"); 2]);
        assert_eq!(d.synth_pstick, [on("Edt_Syn_kPStickEnable"); 3]);
        assert_eq!(
            d.synth_range_index,
            [default("Edt_Syn_kPitchStickRange"); 3]
        );
        assert_eq!(d.kb_hold, on("Edt_SynCom_kKbdHoldEnableCommon"));
        assert_eq!(d.synth_hold_layer, [on("Edt_Syn_kKbdHoldEnableLayer"); 3]);
    }
}
