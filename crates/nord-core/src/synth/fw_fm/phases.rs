//! Note-on operator phases of the FM voice (opt-in, `--synth-fm-phases`).
//!
//! At boot the ARM builds sixteen groups of 48 voice records (`0xC01C3314`): each record takes one
//! `rand()` of the C library (seed 1) and picks multiples of a small fraction of a turn from it.
//! The type apply sends the group of the selection; at note-on the DSP (`0x240D00..0x240E16`)
//! adds the offsets to the operator accumulators. Nothing here is copied firmware data: the rule
//! is reimplemented and the records are computed. Evidence:
//! `docs/research/fm-banks-1-2.md` s11.

use super::FmState;

/// Voice records per group (three DSP cores of 16 voices).
const RECORDS: usize = 48;
/// Groups that draw from `rand()`.
const GROUPS: usize = 16;

/// Offset of every operator of the common record: `0.37` of half a turn.
///
/// VERIFIED: the word the ARM sends for every ratio without a group (emulated boot and strip
/// apply), checked by `flags_and_offsets_keep_the_fingerprint_of_the_arm_run`, exact.
const COMMON: u32 = 0x2F5C_2900;

/// VERIFIED: the value sets of the record builder `0xC01C3314` (in half turns), checked through
/// the records by `flags_and_offsets_keep_the_fingerprint_of_the_arm_run`, exact.
const EIGHTHS: [f32; 4] = [-0.875, -0.125, 0.125, 0.875];
const QUARTERS: [f32; 4] = [-0.75, -0.25, 0.25, 0.75];
const HALVES: [f32; 4] = [-1.0, -0.5, 0.0, 0.5];
const PAIR: [f32; 2] = [-0.5, 0.5];
const FLIP: [f32; 2] = [-1.0, 0.0];

/// What the DSP gets for one voice at note-on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NotePhases {
    /// Operator accumulator is replaced: operator 0 by zero, the others by operator 0's phase.
    pub reset: [bool; 4],
    /// Phase word added per operator (`2^32` = one turn).
    pub offset: [u32; 4],
}

/// The first `rand()` results of the boot (newlib, seed 1); the groups take 48 each, in order.
///
/// VERIFIED: the generator `0xC024DF24` and this order reproduce the emulated boot's records
/// (`flags_and_offsets_keep_the_fingerprint_of_the_arm_run`,
/// exact). ASSUMED: the hardware boot makes no earlier `rand()` call.
const DRAWS: [u32; GROUPS * RECORDS] = {
    let mut out = [0; GROUPS * RECORDS];
    let mut state: u64 = 1;
    let mut i = 0;
    while i < out.len() {
        state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(1);
        out[i] = ((state >> 32) as u32) & 0x7FFF_FFFF;
        i += 1;
    }
    out
};

/// Phase word of `x` half turns, wrapped into `-1..1` as the record constructor does.
fn word(x: f32) -> u32 {
    let wrapped = (f64::from(x) + 7.0) % 2.0 - 1.0;
    (wrapped * 2f64.powi(31)) as i32 as u32
}

/// Offsets of operators 1..=3 in group `g` for the draw `r`.
fn group_offsets(g: usize, r: u32) -> [f32; 3] {
    let at4 = |t: &[f32; 4], shift: u32| t[(r >> shift) as usize & 3];
    let at2 = |t: &[f32; 2], shift: u32| t[(r >> shift) as usize & 1];
    let pair = |a: &[f32; 4]| {
        let x = at4(a, 5);
        [0.0, x, x + at4(&QUARTERS, 8)]
    };
    let triple = |a: &[f32; 4]| {
        let (x, c) = (at4(a, 8), at2(&PAIR, 13));
        [x + at4(&QUARTERS, 5) + c, x, x + c]
    };
    match g {
        0 => [0.0, at4(&EIGHTHS, 5), 0.0],
        1 => [0.0, at4(&QUARTERS, 5), 0.0],
        2 => [0.0, at4(&HALVES, 5), 0.0],
        3 => pair(&EIGHTHS),
        4 => pair(&QUARTERS),
        5 => pair(&HALVES),
        6 => [0.0, 0.0, at4(&QUARTERS, 8)],
        7 => [0.0, at2(&PAIR, 5), 0.0],
        8 => [0.0, at4(&QUARTERS, 5), at4(&HALVES, 8)],
        9 => [0.0, at4(&QUARTERS, 5), 0.0],
        10 => [0.0, at2(&PAIR, 5), at2(&FLIP, 8)],
        11 => [0.0, at2(&FLIP, 5), 0.0],
        12 => triple(&EIGHTHS),
        13 => triple(&QUARTERS),
        14 => triple(&HALVES),
        _ => [0.0, 0.0, at2(&PAIR, 8)],
    }
}

/// Group of a selection (`None`: the common record) by strip type, bank and wave.
fn group_of(ty: u8, bank: u8, wave: u8) -> Option<usize> {
    let half = bank == 1 && wave == 0;
    let one = (bank, wave) == (1, 1) || (bank, wave) == (2, 0);
    let two = (bank, wave) == (1, 2) || (bank, wave) == (2, 12);
    match ty {
        49 if half => Some(0),
        49 if one => Some(1),
        49 if two => Some(2),
        50 | 52 if half => Some(3),
        50 | 52 if one => Some(4),
        50 | 52 if two => Some(5),
        50 | 52 => Some(6),
        51 if two => Some(7),
        51 if bank == 1 && wave == 3 => Some(8),
        51 if (bank, wave) == (1, 4) || (bank, wave) == (2, 24) => Some(9),
        51 if bank == 1 && wave == 5 => Some(10),
        51 if bank == 1 && wave == 6 => Some(11),
        53 if half => Some(12),
        53 if one => Some(13),
        53 if two => Some(14),
        53 => Some(15),
        _ => None,
    }
}

/// Note-on words of voice record `voice` (taken modulo 48) for the selection.
///
/// VERIFIED: offsets and flags equal the ARM's messages for all five types, 86 waves and 48
/// records (emulated boot and strip apply), checked by
/// `flags_and_offsets_keep_the_fingerprint_of_the_arm_run`.
/// VERIFIED (one program): with Unison on, all flags and offsets are zero (the caller's part).
/// ASSUMED: the hardware boot draws nothing from `rand()` before this table, as the emulated one.
pub fn note_phases(ty: u8, bank: u8, wave: u8, voice: usize) -> NotePhases {
    let group = group_of(ty, bank, wave);
    let reset = match group {
        None => [false; 4],
        Some(0..=2) => [true, false, true, false],
        Some(6 | 15) => [true, false, false, true],
        Some(12..=14) => [true; 4],
        Some(_) => [true, false, true, true],
    };
    let offset = match group {
        None => [COMMON; 4],
        Some(g) => {
            let [a, b, c] = group_offsets(g, DRAWS[g * RECORDS + voice % RECORDS]).map(word);
            [0, a, b, c]
        }
    };
    NotePhases { reset, offset }
}

impl FmState {
    /// The DSP's note-on: first pass accumulators take `phases`, the second pass starts at zero.
    ///
    /// VERIFIED (listing `0x240E16..0x240E3A`,
    /// `the_note_on_listing_zeroes_the_second_accumulator_set`): the second set starts at zero.
    /// ASSUMED (read from listing `0x240D00..0x240E3A`, not executed): the order. ASSUMED:
    /// operator `k` of the block is accumulator slot `k`, both lanes alike.
    pub fn note_on(&mut self, phases: &NotePhases) {
        let mut first = 0;
        for (k, slot) in self.acc[0].iter_mut().enumerate() {
            for (l, acc) in slot.iter_mut().enumerate() {
                let base = match (phases.reset[k], k) {
                    (false, _) => *acc,
                    (true, 0) => 0,
                    (true, _) => first,
                };
                *acc = base.wrapping_add(phases.offset[k]);
                if k == 0 && l == 0 {
                    first = *acc;
                }
            }
        }
        self.acc[1] = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FNV-1a over what the ARM sent for every case: types 49..=53, the 25 `FM-H` and 61 `FM-I`
    /// waves, 48 records; per record four flag bytes, then four little-endian offset words.
    #[test]
    fn flags_and_offsets_keep_the_fingerprint_of_the_arm_run() {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for ty in 49..=53 {
            for (bank, waves) in [(1, 25), (2, 61)] {
                for wave in 0..waves {
                    for voice in 0..RECORDS {
                        let p = note_phases(ty, bank, wave, voice);
                        let flags = p.reset.map(u8::from);
                        let words = p.offset.iter().flat_map(|w| w.to_le_bytes());
                        for b in flags.into_iter().chain(words) {
                            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
                        }
                    }
                }
            }
        }
        assert_eq!(h, 0x25fd_966d_0b7c_2965);
    }

    #[test]
    fn other_ratios_of_type_49_get_the_common_record() {
        let p = note_phases(49, 2, 30, 7);
        assert_eq!((p.reset, p.offset), ([false; 4], [COMMON; 4]));
        assert_eq!(note_phases(49, 1, 1, 0), note_phases(49, 2, 0, 48));
    }

    #[test]
    fn note_on_keeps_free_operators_and_ties_reset_ones_to_the_first() {
        let mut s = FmState::default();
        for (k, slot) in s.acc.iter_mut().enumerate() {
            *slot = [[100 + k as u32; 2]; 4];
        }
        s.note_on(&NotePhases {
            reset: [true, false, true, false],
            offset: [0, 5, 7, 9],
        });
        assert_eq!(s.acc[0], [[0; 2], [105; 2], [7; 2], [109; 2]]);
        assert_eq!(s.acc[1], [[0; 2]; 4]);
    }

    /// The DSP clears one register and stores it to the eight second pass words after the four
    /// first pass operators.
    #[test]
    fn the_note_on_listing_zeroes_the_second_accumulator_set() {
        crate::synth::tests_image::for_each_image(|img| {
            assert_eq!(img.imm(0x240E16), 0);
            let zero = |a| img.insn(a).ends_with("= R0");
            for at in [0x240E1A, 0x240E1E, 0x240E22, 0x240E26] {
                assert!(zero(at), "{at:#x}");
            }
            for at in [0x240E2E, 0x240E32, 0x240E36, 0x240E3A] {
                assert!(zero(at), "{at:#x}");
            }
        });
    }
}

#[cfg(test)]
mod layer_tests {
    use crate::synth::{FmProgram, SynthLayer, SynthOscMode};

    fn render(phases: bool, unison: u8) -> Vec<[f32; 2]> {
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Fm;
        s.fw_fm_voice = true;
        s.fm_note_phases = phases;
        s.unison = unison;
        s.fw_fm_program = FmProgram::select(1, 0, 1);
        s.note_on(60, 100);
        (0..512).map(|_| s.render_frame()).collect()
    }

    #[test]
    fn a_new_note_takes_the_phases_only_when_opted_in_and_never_under_unison() {
        assert_ne!(render(true, 0), render(false, 0));
        assert_eq!(render(true, 1), render(false, 1));
    }
}
