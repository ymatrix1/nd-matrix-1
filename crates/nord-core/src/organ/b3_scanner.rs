//! The firmware's vibrato / chorus scanner of the B3 processor stage, per program type
//! (opt-in, `--b3-scanner on`, D22).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9, research
//! `docs/research/organ-scanner-firmware.md`. The scanner is part of processor `0x121E2B`: nine
//! interpolated delay line taps, the dry signal times a gain, four biquad sections and a crossfade
//! against the dry input. The ARM routine `0xC00CA950` selects, per type `0..5` (V1, C1, V2, C2,
//! V3, C3), the tap indices, the dry gain and the sections from tables of its image, which are read
//! here from the user's own OS update file (D128). The stage without this option keeps the
//! crossfade shut and the layer runs the native scanner model ([`super::scanner`]).

use super::b3_bass_fw::Machine;
use super::b3_bass_stage::B3BassStage;
use super::{OrganLayer, ScannerMode};
use crate::dsp_image::resolve_hashed;

/// `(v1.66 offset in bank0_CODE, bytes, rolling hash)` of the chorus sections, the vibrato
/// sections and the three tap rows, which follow each other from `0xC02B0538`.
///
/// VERIFIED: the literals of `0xC00CA950`; the block is in the v1.68 image at `+0x368`. The hash is
/// a fingerprint, not data.
/// Check: `the_arm_tables_are_found_in_both_os_versions`.
const LOCATE: (u32, usize, u64) = (0x2B_0538, 0x12C, 0xDE55_5502_4ECE_B2F9);
/// DM words of record slot 0: parameter block, its dry gain and tap words.
///
/// VERIFIED: `I2` of the processor's record list; `tools/organ_b3_scanner.py arm` (the routine
/// sends exactly these 30 words for each type).
const BLOCK: u32 = 0xB_45CE;
const DRY_GAIN: u32 = BLOCK + 0x0C;
const TAPS: u32 = BLOCK + 0x10;
/// Vibrato on / off and the mute the ARM holds while it reprograms the block: the crossfade is
/// their product, smoothed by the processor (VERIFIED,
/// `stage_tests::the_crossfade_is_the_product_of_the_switch_and_mute_words`).
const ENABLE: u32 = 0xB_44AE;
const UNMUTE: u32 = 0xB_44B0;
/// VERIFIED: the ARM's vibrato handler sends `0x7FFFFF` to `0xB44AE` through the int sender
/// `0xC001FF18` (literals at `0xC0120F6C` / `0xC0120FB8`, v1.66, read by
/// `stage_tests::the_switch_word_is_the_handlers_literal`).
const ENABLE_ON: u32 = 0x3F7F_FFFE;
/// Dry gain of a chorus type, Q23.
///
/// VERIFIED: the literal of `0xC00CA950` (the B3 Bass object passes `0x800000` instead); vibrato
/// types pass 0.
/// Check: `the_scanner_types_are_bit_exact_against_the_oracle_golden`.
const CHORUS_DRY_Q23: u32 = 0x59_9999;

/// Words one type sends: 9 tap indices, the dry gain and 5 coefficients of each of 4 sections.
///
/// VERIFIED: the words of `0xC00CA950` (`docs/research/organ-scanner-firmware.md`), checked by the
/// oracle hashes of `b3_scanner_tests.rs`.
/// Checks: `the_scanner_types_are_bit_exact_against_the_oracle_golden`, `tools/organ_b3_scanner.py arm`.
pub(super) const TYPE_WORDS: usize = 30;

/// The routine's tables, raw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScannerTables {
    /// Chorus then vibrato: four sections of `b0 b1 b2 a0 a1 a2`, Q23.
    sections: [[u32; 24]; 2],
    /// Tap indices of depth 1, 2 and 3.
    taps: [[u32; 9]; 3],
}

/// `f32` bits of a signed Q23 word, truncated toward zero as the ARM conversion does.
fn q23_bits(value: u32) -> u32 {
    let signed = value as i32;
    let magnitude = signed.unsigned_abs();
    if magnitude == 0 {
        return 0;
    }
    let top = 31 - magnitude.leading_zeros();
    let mantissa = if top <= 23 {
        magnitude << (23 - top)
    } else {
        magnitude >> (top - 23)
    };
    let sign = if signed < 0 { 0x8000_0000 } else { 0 };
    sign | ((top + 127 - 23) << 23) | (mantissa & 0x7F_FFFF)
}

impl ScannerTables {
    /// The tables of `bank0_CODE` (setup time).
    pub(super) fn read(code: &[u8]) -> Result<Self, String> {
        let at = resolve_hashed(code, &[LOCATE])?;
        let start = *at.first().ok_or("the B3 scanner tables were not found")?;
        let block = code
            .get(start..start + LOCATE.1)
            .ok_or("the B3 scanner tables end outside bank0_CODE")?;
        let mut at = 0;
        let mut next = || {
            let w = [block[at], block[at + 1], block[at + 2], block[at + 3]];
            at += 4;
            u32::from_le_bytes(w)
        };
        Ok(Self {
            sections: std::array::from_fn(|_| std::array::from_fn(|_| next())),
            taps: std::array::from_fn(|_| std::array::from_fn(|_| next())),
        })
    }

    /// Made up tables for tests without the OS file: section `s` of table `t` holds `b0 = 1` in
    /// vibrato and `0.5` in chorus, and the tap `i` of depth `d` is `3 i + d + 1` (made up).
    #[cfg(test)]
    pub(super) fn synthetic() -> Self {
        Self {
            sections: std::array::from_fn(|t| {
                std::array::from_fn(|i| if i % 6 == 0 { (t as u32 + 1) << 22 } else { 0 })
            }),
            // made up: no list here may equal a firmware tap table (D128)
            taps: std::array::from_fn(|d| std::array::from_fn(|i| (3 * i + d + 1) as u32)),
        }
    }

    /// `(DM address, bits)` of type `0..=5` (VERIFIED against the routine; larger values are 5).
    /// Check: `the_scanner_types_are_bit_exact_against_the_oracle_golden`.
    pub(super) fn words(&self, kind: u8) -> [(u32, u32); TYPE_WORDS] {
        let kind = usize::from(kind.min(5));
        let chorus = kind % 2 == 1;
        let mut out = [(0, 0); TYPE_WORDS];
        for (i, (slot, &tap)) in out.iter_mut().zip(&self.taps[kind / 2]).enumerate() {
            *slot = (TAPS + i as u32, tap);
        }
        out[9] = (DRY_GAIN, q23_bits(if chorus { CHORUS_DRY_Q23 } else { 0 }));
        let table = &self.sections[usize::from(!chorus)];
        for section in 0..4 {
            let base = if section < 2 { BLOCK - 18 } else { BLOCK - 4 } + section as u32 % 2;
            let c = &table[6 * section..6 * section + 6];
            // `a0` (index 3) is not sent
            for (k, &v) in [c[0], c[1], c[2], c[4], c[5]].iter().enumerate() {
                out[10 + 5 * section + k] = (base + 2 * k as u32, q23_bits(v));
            }
        }
        out
    }
}

/// The type id of the program's scanner setting (`None`: off).
///
/// VERIFIED: the ARM's order `0..5` is V1, C1, V2, C2, V3, C3, as the preset decoder reads it
/// (`stage_tests::the_program_modes_pick_the_words_of_their_name_from_the_os_file`).
pub(super) fn type_of(mode: ScannerMode) -> Option<u8> {
    match mode {
        ScannerMode::Off => None,
        ScannerMode::V1 => Some(0),
        ScannerMode::C1 => Some(1),
        ScannerMode::V2 => Some(2),
        ScannerMode::C2 => Some(3),
        ScannerMode::V3 => Some(4),
        ScannerMode::C3 => Some(5),
    }
}

impl B3BassStage {
    /// Programs the scanner of the B3 processor for type `kind`, or shuts the crossfade (`None`,
    /// the state the stage is built in). Cheap when nothing changed.
    ///
    /// ASSUMED: the words are written at once; the firmware mutes the scanner for 10 timer ticks
    /// around a change.
    pub(super) fn set_scanner(&mut self, kind: Option<u8>) {
        if !self.is_b3 || self.scanner == kind {
            return;
        }
        self.scanner = kind;
        let tables = self.scanner_tables.clone();
        write_words(self.machine_mut(), &tables, kind);
    }
}

/// Writes the words and the switch of type `kind` into the machine, or shuts the crossfade
/// (`None`). No allocation.
pub(super) fn write_words(machine: &mut Machine, tables: &ScannerTables, kind: Option<u8>) {
    match kind.map(|k| tables.words(k)) {
        Some(words) => {
            for (address, bits) in words {
                machine.wr(address, bits);
            }
            machine.wr(UNMUTE, 1.0f32.to_bits());
            machine.wr(ENABLE, ENABLE_ON);
        }
        None => machine.wr(ENABLE, 0),
    }
}

impl OrganLayer {
    /// Lets the B3 processor stage run the firmware scanner of the program's vibrato type in place
    /// of the native model (`--b3-scanner on`); only with [`Self::set_b3_processor`] on.
    pub fn set_b3_scanner(&mut self, on: bool) {
        self.b3_scanner = on;
    }

    /// Whether the firmware scanner is chosen.
    pub fn b3_scanner_on(&self) -> bool {
        self.b3_scanner
    }

    /// `true` when a firmware scanner (the stage's or the scanner-only model's) stands in for the
    /// native one.
    pub(super) fn b3_scanner_replaces(&self) -> bool {
        (self.b3_scanner && self.b3_fw_active()) || self.b3_scan_type().is_some()
    }
}

#[cfg(test)]
mod q23_tests {
    use super::*;

    #[test]
    fn q23_words_become_floats() {
        assert_eq!(q23_bits(0), 0);
        assert_eq!(q23_bits(0x80_0000), 1.0f32.to_bits());
        assert_eq!(q23_bits(CHORUS_DRY_Q23), 0x3F33_3332);
        assert_eq!(q23_bits(0x180_0000), 3.0f32.to_bits());
        assert_eq!(q23_bits((-0x40_0000i32) as u32), (-0.5f32).to_bits());
    }
}

#[cfg(test)]
#[path = "b3_scanner_tests.rs"]
mod stage_tests;
