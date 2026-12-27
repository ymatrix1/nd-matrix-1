//! The Farfisa tab law of the ARM: the 21 processor words a registration sends.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.8. Research:
//! `docs/research/organ-farfisa-tab-law.md`.
//!
//! The nine drawbar fields are nine tab switches (on at position 4 or more). The ARM routine
//! `0xC022C6A8` turns them into nine tab weights, three group gains, a three word filter row,
//! two coefficient sets and the lattice flag of the processor `0x122B85`. Without these words the
//! processor plays the registration of the model install, whatever the program says.
//!
//! Nothing of the firmware is stored (D128): the filter rows and group gains are read from the
//! user's OS update file, and the coefficient sets come from running the ARM initialiser's few
//! instructions over that file.
//!
//! Real-time safety: [`FarfisaTabTables::words`] does not allocate, lock or do I/O.

/// First register slot of the organ layer A words.
const FLAG: u32 = 0xC_2C2C;
const ROW: [u32; 3] = [0xC_2C3C, 0xC_2C38, 0xC_2C36];
const COEFF: u32 = 0xC_2CC6;
const WEIGHTS: u32 = 0xC_2CCE;
const GROUP_A: u32 = 0xC_2D5A;
const GROUP_B: u32 = 0xC_2D5B;
const GROUP_C: u32 = 0xC_2D5E;
const LADDER: u32 = 0xC_2D76;

/// Words one registration writes.
#[cfg(test)]
pub(super) const WORDS: usize = 21;

/// VERIFIED: a tab is on from position 4 (ARM boot with positions 3 and 4 in the third field;
/// `tools/arm_farfisa_tabs.py`, `docs/research/organ-farfisa-tab-law.md`).
const TAB_ON: u8 = 4;
/// VERIFIED: the weight of an enabled tab, `0x600000` in Q23 (literal of `0xC022C6A8`).
/// Check: `the_law_reproduces_the_captured_arm_words`.
const TAB_WEIGHT: u32 = 0x60_0000;
/// Scale of the ARM's integer to float sender `0xC001FF18` (VERIFIED: every captured word).
/// Check: `the_law_reproduces_the_captured_arm_words`.
const Q23: f32 = 8_388_608.0;

/// `bank0_CODE` offsets of the 18 word block (four filter rows of three, six group gains) for OS
/// v1.66 and v1.68, and of the coefficient initialiser.
///
/// VERIFIED: the block and the initialiser are found in both images with identical content.
/// Check: `the_arm_tables_are_found_in_both_os_versions`.
const BLOCK_AT: [usize; 2] = [0x44_3E60, 0x44_4200];
const INIT_AT: [usize; 2] = [0x2_C5BC, 0x2_C544];
const BLOCK: usize = 18;
/// RAM offsets (from the initialiser's base register) of the six coefficient sets: four of the
/// `0xC2CC6` block (tabs 3 and 7), then the two of `0xC2D76` (tab 6 or 8 on, else off).
const SET_OFFSET: u32 = 0x360;
const SETS: usize = 6;
/// FNV-1a 64 of the block and the six sets (a check value, not firmware content).
const TABLES_FNV: u64 = 0x905f_64fc_ea54_8111;

/// The tables of the law.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct FarfisaTabTables {
    rows: [[u32; 3]; 4],
    gains: [u32; 6],
    sets: [[u32; 4]; SETS],
}

// no derive: a debug dump must not print firmware table words
impl std::fmt::Debug for FarfisaTabTables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FarfisaTabTables")
    }
}

/// The tab switches of nine drawbar fields, bit `n` for field `n`.
pub(super) fn tab_mask(drawbars: &[u8; 9]) -> u16 {
    drawbars
        .iter()
        .enumerate()
        .filter(|(_, &d)| d >= TAB_ON)
        .fold(0, |m, (n, _)| m | 1 << n)
}

fn word_at(code: &[u8], at: usize) -> Option<u32> {
    let b = code.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Runs the coefficient initialiser at byte `start` of `code` and returns the words it stores
/// from [`SET_OFFSET`]. Only the instructions that routine uses are known (`ldr`/`ldrd` from
/// the literal pool, `mov`, `mvn`, `add` with an immediate, `str`, `strd`, `push`, `pop`,
/// `bx lr`); anything else is `None`.
fn run_init(code: &[u8], start: usize) -> Option<[[u32; 4]; SETS]> {
    let mut reg = [0u32; 16];
    let mut base = None;
    let mut out = [[None::<u32>; 4]; SETS];
    for i in 0..64 {
        let at = start + 4 * i;
        let op = word_at(code, at)?;
        let (rn, rd) = ((op >> 16 & 15) as usize, (op >> 12 & 15) as usize);
        let split = (op >> 4 & 0xF0 | op & 0xF) as usize;
        let rotated = (op & 0xFF).rotate_right((op >> 8 & 15) * 2);
        let pc = at + 8;
        let mut store = |address: u32, value: u32, base: u32| {
            let k = address.wrapping_sub(base.wrapping_add(SET_OFFSET)) as usize / 4;
            if let Some(slot) = out.get_mut(k / 4) {
                slot[k % 4] = Some(value);
            }
        };
        if op == 0xE12F_FF1E {
            let mut sets = [[0; 4]; SETS];
            for (s, o) in sets.iter_mut().zip(out) {
                for (w, v) in s.iter_mut().zip(o) {
                    *w = v?;
                }
            }
            return Some(sets);
        } else if op & 0xFFFF_0000 == 0xE92D_0000 || op & 0xFFFF_0000 == 0xE8BD_0000 {
            // push / pop of the saved registers
        } else if op & 0xFFFF_0000 == 0xE59F_0000 {
            reg[rd] = word_at(code, pc + (op & 0xFFF) as usize)?;
            // the first literal is the RAM base of the tables
            base.get_or_insert(reg[rd]);
        } else if op & 0xFFF0_0000 == 0xE3A0_0000 {
            reg[rd] = rotated;
        } else if op & 0xFFF0_0000 == 0xE3E0_0000 {
            reg[rd] = !rotated;
        } else if op & 0xFFF0_0000 == 0xE280_0000 {
            let source = if rn == 15 { pc as u32 } else { reg[rn] };
            reg[rd] = source.wrapping_add(rotated);
        } else if op & 0xFFF0_0000 == 0xE580_0000 {
            store(reg[rn].wrapping_add(op & 0xFFF), reg[rd], base.unwrap_or(0));
        } else if op & 0xFFF0_00F0 == 0xE1C0_00F0 && rd < 15 {
            let a = reg[rn].wrapping_add(split as u32);
            let b = base.unwrap_or(0);
            store(a, reg[rd], b);
            store(a.wrapping_add(4), reg[rd + 1], b);
        } else if op & 0xFFF0_00F0 == 0xE1C0_00D0 && rd < 15 {
            // `add rN, pc, #imm` before it made `rn` a code offset
            let a = reg[rn] as usize + split;
            reg[rd] = word_at(code, a)?;
            reg[rd + 1] = word_at(code, a + 4)?;
        } else {
            return None;
        }
    }
    None
}

impl FarfisaTabTables {
    /// The tables of an unpacked `bank0_CODE`.
    pub(super) fn from_code(code: &[u8]) -> Result<Self, String> {
        for (block_at, init_at) in BLOCK_AT.into_iter().zip(INIT_AT) {
            let block: Option<Vec<u32>> = (0..BLOCK)
                .map(|i| word_at(code, block_at + 4 * i))
                .collect();
            let (Some(block), Some(sets)) = (block, run_init(code, init_at)) else {
                continue;
            };
            let bytes: Vec<u8> = block
                .iter()
                .chain(sets.iter().flatten())
                .flat_map(|w| w.to_le_bytes())
                .collect();
            if crate::firmware_setting::fnv1a64(&bytes) != TABLES_FNV {
                continue;
            }
            return Ok(Self {
                rows: std::array::from_fn(|r| std::array::from_fn(|c| block[3 * r + c])),
                gains: std::array::from_fn(|n| block[12 + n]),
                sets,
            });
        }
        Err("Farfisa tab tables not found (OS v1.66 and v1.68 are known)".into())
    }

    /// Gives `write` the 21 `(address, float bits)` words of the tab switches `mask`.
    pub(super) fn words(&self, mask: u16, mut write: impl FnMut(u32, u32)) {
        let t = |n: u16| mask >> n & 1 != 0;
        let float = |q: u32| (q as i32 as f32 / Q23).to_bits();
        let low = t(1) || t(2) || t(6);
        write(FLAG, float(if t(5) || t(7) { Q23 as u32 } else { 0 }));
        let row = &self.rows[usize::from(low) * 2 + usize::from(t(0))];
        for (at, &q) in ROW.iter().zip(row) {
            write(*at, float(q));
        }
        let coeff = usize::from(t(6)) * 2 + usize::from(t(2));
        for (at, &q) in (COEFF..).zip(&self.sets[coeff]) {
            write(at, float(q));
        }
        let on = [t(0) || low, t(1), t(3), t(4), t(5) || t(7), t(8)];
        for (at, &o) in (WEIGHTS..).zip(&on) {
            write(at, float(if o { TAB_WEIGHT } else { 0 }));
        }
        // the group gain follows the number of weighted tabs, the last weight not counted
        let count = on[..5].iter().filter(|&&o| o).count();
        let gain = self.gains[count];
        for (at, o) in [
            (GROUP_A, t(0) || t(1)),
            (GROUP_B, t(2) || t(3) || t(4) || t(5)),
            (GROUP_C, t(6) || t(7)),
        ] {
            write(at, float(if o { gain } else { 0 }));
        }
        let ladder = &self.sets[if t(5) || t(7) { 4 } else { 5 }];
        for (at, &q) in (LADDER..).zip(ladder) {
            write(at, float(q));
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Made-up tables (no firmware values): every word is its own index.
    pub(in crate::organ) fn synthetic_tables() -> FarfisaTabTables {
        FarfisaTabTables {
            rows: std::array::from_fn(|r| std::array::from_fn(|c| (100 + 3 * r + c) as u32)),
            gains: std::array::from_fn(|n| n as u32 * 1000),
            sets: std::array::from_fn(|s| std::array::from_fn(|w| (200 + 4 * s + w) as u32)),
        }
    }

    fn collect(t: &FarfisaTabTables, mask: u16) -> std::collections::BTreeMap<u32, u32> {
        let mut m = std::collections::BTreeMap::new();
        t.words(mask, |a, v| {
            m.insert(a, v);
        });
        m
    }

    fn q(v: u32) -> u32 {
        (v as f32 / Q23).to_bits()
    }

    #[test]
    fn a_tab_is_on_from_position_four() {
        assert_eq!(tab_mask(&[0, 3, 4, 8, 0, 0, 0, 0, 5]), 0b1_0000_1100);
    }

    #[test]
    fn a_registration_writes_twenty_one_words_and_picks_rows_by_tab() {
        let t = synthetic_tables();
        let off = collect(&t, 0);
        assert_eq!(off.len(), WORDS);
        assert_eq!(off[&ROW[0]], q(100), "row 0: no tab");
        assert_eq!(off[&GROUP_A], 0);
        assert_eq!(off[&COEFF], q(200));
        assert_eq!(off[&LADDER], q(220), "the off ladder");
        // tabs 1, 2 and 7 (fields 0, 1, 6)
        let m = collect(&t, 0b100_0011);
        assert_eq!(m[&ROW[0]], q(109), "row 3: low and first tab");
        assert_eq!(m[&COEFF], q(208), "set 2: tab 7 without tab 3");
        assert_eq!(m[&WEIGHTS], q(TAB_WEIGHT));
        assert_eq!(m[&(WEIGHTS + 1)], q(TAB_WEIGHT));
        assert_eq!(m[&(WEIGHTS + 2)], 0);
        assert_eq!(m[&GROUP_A], q(2000), "two weighted tabs");
        assert_eq!(m[&GROUP_B], 0);
        assert_eq!(m[&GROUP_C], q(2000));
        assert_eq!(m[&FLAG], 0);
    }

    #[test]
    fn tabs_six_and_eight_select_the_second_lattice_and_ladder() {
        let t = synthetic_tables();
        for mask in [1 << 5, 1 << 7] {
            let m = collect(&t, mask);
            assert_eq!(m[&FLAG], 1.0f32.to_bits());
            assert_eq!(m[&LADDER], q(216));
            assert_eq!(m[&(WEIGHTS + 4)], q(TAB_WEIGHT));
        }
    }

    #[test]
    fn the_initialiser_runner_follows_stores_and_literal_loads() {
        // made-up program: r3 = base literal, r0 = 7, r1 = !1, six `strd` of the pair
        let mut ops: Vec<u32> = vec![0xE59F_3000, 0xE3A0_0007, 0xE3E0_1001];
        for set in 0..SETS as u32 * 2 {
            // add r2, r3, #0x360 ; strd r0, r1, [r2, #8 * set]
            ops.push(0xE283_2E36);
            let off = 8 * set;
            ops.push(0xE1C2_00F0 | (off & 0xF0) << 4 | off & 0xF);
        }
        ops.push(0xE12F_FF1E);
        let literal_at = 4 * ops.len();
        ops[0] |= (literal_at - 8) as u32;
        ops.push(0x1000_0000);
        let code: Vec<u8> = ops.iter().flat_map(|w| w.to_le_bytes()).collect();
        let sets = run_init(&code, 0).unwrap();
        assert_eq!(sets[5], [7, !1, 7, !1]);
        assert!(run_init(&[0; 64], 0).is_none(), "unknown instruction");
        assert!(FarfisaTabTables::from_code(&code).is_err());
    }

    /// VERIFIED: the law over the tables of the user's file gives, word for word, what the booted
    /// ARM firmware sent for 14 programs (no tab, all tabs, each tab alone, positions 3 and 4,
    /// two tabs). The fingerprint was taken from those captures
    /// (`tools/arm_farfisa_tabs.py`). Needs the update file; skipped with a note without it.
    #[test]
    fn the_law_reproduces_the_captured_arm_words() {
        let Ok(path) = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV) else {
            nord_testskip::skip("needs the OS update file");
            return;
        };
        let (code, _) =
            crate::dsp_image::bank0_code_and_version(std::path::Path::new(&path)).unwrap();
        let t = FarfisaTabTables::from_code(&code).unwrap();
        let mut cases: Vec<[u8; 9]> = vec![[0; 9], [8; 9]];
        cases.extend((0..9).map(|i| std::array::from_fn(|j| if i == j { 8 } else { 0 })));
        cases.extend([
            [0, 0, 3, 0, 0, 0, 0, 0, 0],
            [0, 0, 4, 0, 0, 0, 0, 0, 0],
            [8, 8, 0, 0, 0, 0, 0, 0, 0],
        ]);
        let bytes: Vec<u8> = cases
            .iter()
            .flat_map(|c| collect(&t, tab_mask(c)).into_values())
            .flat_map(u32::to_le_bytes)
            .collect();
        assert_eq!(
            crate::firmware_setting::fnv1a64(&bytes),
            0x685a_587a_c42e_a2b0
        );
    }
}
