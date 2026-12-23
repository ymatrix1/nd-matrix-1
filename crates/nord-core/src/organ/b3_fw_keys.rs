//! Key-down state of the B3 processor `0x121E2B` (model 0): the weight windows and the gain word
//! from the per-footage ARM key-down table.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Research: `docs/research/b3-stage-fw.md`. The
//! table `b3-fw-keys.csv` holds the window positions of the real ARM key-down of
//! `Edt_Org_kModel = 0` (`tools/organ_bass_state.py capture --model 0`, one run per drawbar at
//! level 8, merged by `tools/organ_b3_fw_keys.py build --positions`): for every key 24..=108 and
//! footage, the word of window 1 (`DM 0x951F1 + k`) the drawbar item adds to, and the word of
//! window 2 (`DM 0x95241 + k`) of the percussion item. The increments themselves, and the step `S`
//! of the gain word, come from the user's OS update file ([`KeyTables`], D128). The state of a set
//! of held keys is their sum in press order, each footage
//! scaled by the drawbar level gain over the level 8 gain (ASSUMED linear, checked by
//! `drawbar_levels_scale_the_footage_increments`).
//!
//! The Bass stage (model 5) uses the same code on `bass-fw-keys.csv`, where the linear law is
//! VERIFIED against ARM runs of mixed settings and window 2 follows the percussion harmonic
//! (`docs/research/organ-bass-key-tables.md`).

use super::b3_fw_key_tables::KeyTables;
use super::drawbar::{drawbar_gain_law, DrawbarLaw};

const CSV: &str = include_str!("../../../../docs/research/data/b3-fw-keys.csv");
/// The same table on model 5, plus footage 10 = percussion rows of the 3rd harmonic.
#[cfg(test)]
const BASS_CSV: &str = include_str!("../../../../docs/research/data/bass-fw-keys.csv");
/// First and last key of the table.
pub(super) const FIRST_KEY: usize = 24;
const KEYS: usize = 85;
/// Words of window 1 and window 2.
///
/// VERIFIED: the B3 processor `0x121E2B` reads 40 pairs from each
/// (`b3_bass_fw/native/b3_head.rs`, `PAIRS`; `b3_mid.rs` starts at `+2 * PAIRS`), and the ARM
/// key-down writes up to word 78 of both (`tools/organ_bass_state.py capture --model 0`), checked by
/// `the_top_footage_reaches_the_window`. The Bass processor reads 56 and 68.
pub(super) const W1_WORDS: usize = 80;
pub(super) const W2_WORDS: usize = 80;
const FOOTAGES: usize = 9;
/// Footage column of the percussion rows: 2nd harmonic, 3rd harmonic (Bass table).
const PERC_SECOND: usize = 9;
#[cfg(test)]
const PERC_THIRD: usize = 10;
/// Words of window 2 the 3rd harmonic sits above the 2nd, and the last word it writes.
///
/// VERIFIED: ARM key-down with `kB3PercHarmonic = 1`, keys up to 95
/// (`docs/research/organ-percussion-path.md`).
const THIRD_SHIFT: usize = 7;
const THIRD_LAST_WORD: usize = 78;
/// Start of each segment of [`phi`]: `(S, G, slope)`. The slopes go 1, 1/2, 1/4, 1/8, then jump to
/// 1/32, 1/64, 1/128 and `G` stops at 511/512.
///
/// VERIFIED: every one of the 85 words of the ARM ascending run of keys 24..108 at `888888888`
/// (`tools/organ_bass_state.py capture --model 0`) against the sum of the single drawbar steps
/// (`docs/research/organ-keydown-gain.md`), test `g_follows_the_arm_run_up_to_its_ceiling`.
const PHI_KNOTS: [(f32, f32, f32); 8] = [
    (0.0, 0.0, 1.0),
    (0.5, 0.5, 0.5),
    (1.0, 0.75, 0.25),
    (1.5, 0.875, 0.125),
    (2.25, 0.968_75, 0.031_25),
    (2.75, 0.984_375, 0.015_625),
    (3.5, 0.996_093_75, 0.007_812_5),
    (3.75, 0.998_046_9, 0.0),
];

/// Increments of one key: per footage `(window 1 index, delta)` rows and the step of `S`, and the
/// window 2 rows of the percussion item.
#[derive(Debug, Clone, Default)]
struct KeyRows {
    w1: [Vec<(u8, f32)>; FOOTAGES],
    step: [f32; FOOTAGES],
    w2: Vec<(u8, f32)>,
    /// Window 2 rows with the percussion set to the 3rd harmonic (Bass table only).
    w2_third: Vec<(u8, f32)>,
}

/// Held keys, drawbars and the windows they produce.
#[derive(Debug, Clone)]
pub(super) struct B3Keys {
    rows: Vec<KeyRows>,
    drawbars: [u8; FOOTAGES],
    third: bool,
    order: [u8; 128],
    len: usize,
    w1: [f32; W1_WORDS],
    w2: [f32; W2_WORDS],
    s: f32,
}

/// `G = phi(S)`: the soft clip of the plain step sum, piecewise linear over [`PHI_KNOTS`] (shared
/// with the Bass law, `b3_bass_state.rs`).
pub(super) fn phi(s: f32) -> f32 {
    let &(s0, g0, slope) = PHI_KNOTS
        .iter()
        .rev()
        .find(|k| s >= k.0)
        .unwrap_or(&PHI_KNOTS[0]);
    g0 + (s - s0) * slope
}

impl B3Keys {
    /// The B3 table: the window positions of `b3-fw-keys.csv` with the values of `tables` (setup
    /// time only). The capture has the 2nd harmonic only; a 3rd harmonic key writes the word
    /// [`THIRD_SHIFT`] above, up to [`THIRD_LAST_WORD`].
    pub(super) fn new(tables: &KeyTables) -> Self {
        let mut rows = vec![KeyRows::default(); KEYS];
        for line in CSV.lines().skip(1) {
            let f: Vec<usize> = line.split(',').filter_map(|v| v.parse().ok()).collect();
            let [key, foot, win, idx] = f[..] else {
                continue;
            };
            let Some(r) = key.checked_sub(FIRST_KEY).and_then(|k| rows.get_mut(k)) else {
                continue;
            };
            let idx = idx as u8;
            if win == 1 {
                let (weight, step) = tables.drawbar(key, foot);
                r.w1[foot].push((idx, weight));
                r.step[foot] = step;
            } else {
                debug_assert_eq!(foot, PERC_SECOND);
                r.w2.push((idx, tables.percussion(key, false)));
                let third = key - FIRST_KEY + THIRD_SHIFT;
                if third <= THIRD_LAST_WORD {
                    r.w2_third.push((third as u8, tables.percussion(key, true)));
                }
            }
        }
        Self::with_rows(rows)
    }

    /// The table of the Bass model (model 5), with both percussion harmonics.
    #[cfg(test)]
    pub(super) fn new_bass() -> Self {
        let mut rows = vec![KeyRows::default(); KEYS];
        for line in BASS_CSV.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let (Some(key), Some(foot), Some(win), Some(idx)) = (
                f[0].parse::<usize>()
                    .ok()
                    .and_then(|k| k.checked_sub(FIRST_KEY)),
                f[1].parse::<usize>().ok(),
                f[2].parse::<usize>().ok(),
                f[3].parse::<u8>().ok(),
            ) else {
                continue;
            };
            let v = f32::from_bits(u32::from_str_radix(&f[4][2..], 16).unwrap_or(0));
            let Some(r) = rows.get_mut(key) else { continue };
            match win {
                0 => r.step[foot] = v,
                1 => r.w1[foot].push((idx, v)),
                _ if foot == PERC_THIRD => r.w2_third.push((idx, v)),
                _ => r.w2.push((idx, v)),
            }
        }
        Self::with_rows(rows)
    }

    fn with_rows(rows: Vec<KeyRows>) -> Self {
        Self {
            rows,
            drawbars: [8; FOOTAGES],
            third: false,
            order: [0; 128],
            len: 0,
            w1: [0.0; W1_WORDS],
            w2: [0.0; W2_WORDS],
            s: 0.0,
        }
    }

    fn holds(&self, key: u8) -> bool {
        self.order[..self.len].contains(&key)
    }

    fn apply(&mut self, key: u8) {
        let Some(r) = usize::from(key)
            .checked_sub(FIRST_KEY)
            .and_then(|k| self.rows.get(k))
        else {
            return;
        };
        for j in 0..FOOTAGES {
            let g = drawbar_gain_law(self.drawbars[j], DrawbarLaw::Firmware);
            if g == 0.0 {
                continue;
            }
            for &(i, d) in &r.w1[j] {
                self.w1[usize::from(i)] += d * g;
            }
            self.s += r.step[j] * g;
        }
        for &(i, d) in if self.third { &r.w2_third } else { &r.w2 } {
            self.w2[usize::from(i)] += d;
        }
    }

    fn rebuild(&mut self) {
        let (order, len) = (self.order, self.len);
        self.w1 = [0.0; W1_WORDS];
        self.w2 = [0.0; W2_WORDS];
        self.s = 0.0;
        for &k in &order[..len] {
            self.apply(k);
        }
    }

    /// Key-down in press order (a held key is ignored).
    pub(super) fn key_down(&mut self, key: u8) {
        if key > 127 || self.holds(key) {
            return;
        }
        self.order[self.len] = key;
        self.len += 1;
        self.apply(key);
    }

    /// Key-up: the state is replayed without the key.
    pub(super) fn key_up(&mut self, key: u8) {
        let Some(pos) = self.order[..self.len].iter().position(|&k| k == key) else {
            return;
        };
        self.order.copy_within(pos + 1..self.len, pos);
        self.len -= 1;
        self.rebuild();
    }

    /// New drawbar levels `0..=8`; the held keys are replayed when they changed.
    #[cfg(test)]
    pub(super) fn set_drawbars(&mut self, d: &[u8; FOOTAGES]) -> bool {
        self.set_registration(d, self.third)
    }

    /// Drawbar levels and percussion harmonic (`third`); replays the held keys when they changed.
    ///
    /// ASSUMED for a change while keys are held: the ARM only writes at a key-down.
    pub(super) fn set_registration(&mut self, d: &[u8; FOOTAGES], third: bool) -> bool {
        let changed = *d != self.drawbars || third != self.third;
        if changed {
            self.drawbars = *d;
            self.third = third;
            self.rebuild();
        }
        changed
    }

    /// `G` (`DM 0xB44C9`).
    pub(super) fn g(&self) -> f32 {
        phi(self.s)
    }

    /// Windows 1 and 2.
    pub(super) fn windows(&self) -> (&[f32; W1_WORDS], &[f32; W2_WORDS]) {
        (&self.w1, &self.w2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::b3_bass_fw::real_image;

    /// A chord on made up tables: the key state logic, no firmware values.
    fn chord(keys: &[u8], d: [u8; 9]) -> B3Keys {
        chord_of(&KeyTables::synthetic(), keys, d)
    }

    fn chord_of(tables: &KeyTables, keys: &[u8], d: [u8; 9]) -> B3Keys {
        let mut b = B3Keys::new(tables);
        b.set_drawbars(&d);
        for &k in keys {
            b.key_down(k);
        }
        b
    }

    #[test]
    fn the_positions_file_holds_no_values() {
        assert_eq!(CSV.lines().next(), Some("key,footage,window,index"));
        assert!(CSV.lines().skip(1).all(|l| l.split(',').count() == 4));
        assert!(CSV.lines().skip(1).all(|l| !l.contains('x')));
    }

    /// The 2nd harmonic rows are the percussion weights of `b3_perc_fw`, and the 3rd harmonic rows
    /// move them a fifth (7 words) up. Needs the OS update file.
    #[test]
    fn the_b3_table_holds_the_percussion_weights_of_both_harmonics() {
        let Some(image) = real_image() else { return };
        let b = B3Keys::new(&image.keys);
        let row = &b.rows[60 - FIRST_KEY];
        let second = crate::organ::b3_perc_fw::perc_key_weight(60);
        let third = crate::organ::b3_perc_fw::perc_third_weight(60);
        assert_eq!(row.w2, vec![(36u8, second)]);
        assert_eq!(row.w2_third, vec![(43u8, third)]);
        // keys 96 and up write no 3rd harmonic word
        assert!(b.rows[96 - FIRST_KEY].w2_third.is_empty());
    }

    #[test]
    fn the_table_covers_every_key_and_footage() {
        let b = B3Keys::new(&KeyTables::synthetic());
        assert!(b.rows.iter().all(|r| r.w2.len() == 1));
        assert!(b.rows.iter().all(|r| r.w1.iter().all(|w| w.len() == 1)));
    }

    /// Drawbar 9 (1') of key 60 writes word 60, past the Bass processor's 56 (`tools/
    /// organ_bass_state.py capture --model 0`).
    #[test]
    fn the_top_footage_reaches_the_window() {
        let b = chord(&[60], [0, 0, 0, 0, 0, 0, 0, 0, 8]);
        let (w1, _) = b.windows();
        assert!(w1[60] > 0.0, "{}", w1[60]);
        assert_eq!(w1.iter().filter(|w| **w != 0.0).count(), 1);
    }

    /// VERIFIED: window words of the captured chord (key-down 60 64 67, drawbars `888000000`,
    /// `b3-fw-chord-delta.csv`): words `0x951FD + ..` and `0x95265 + ..` within f32 rounding.
    /// Needs the OS update file.
    #[test]
    fn the_chord_windows_equal_the_captured_words() {
        let Some(image) = real_image() else { return };
        let b = chord_of(&image.keys, &[60, 64, 67], [8, 8, 8, 0, 0, 0, 0, 0, 0]);
        let (w1, w2) = b.windows();
        let delta = include_str!("../../../../docs/research/data/b3-fw-chord-delta.csv");
        let mut seen = 0;
        for line in delta.lines().filter(|l| l.starts_with("M,")) {
            let f: Vec<&str> = line.split(',').collect();
            let base = usize::from_str_radix(f[1], 16).unwrap();
            for (k, w) in f[2].split(' ').enumerate() {
                let (a, v) = (
                    base + k,
                    f32::from_bits(u32::from_str_radix(w, 16).unwrap()),
                );
                let got = match a {
                    0x9_51F1..=0x9_5240 => w1[a - 0x9_51F1],
                    0x9_5241..=0x9_5290 => w2[a - 0x9_5241],
                    _ => continue,
                };
                assert!(
                    (got - v).abs() <= 1e-6 * v.abs().max(1e-3),
                    "{a:x}: {got} {v}"
                );
                seen += 1;
            }
        }
        assert_eq!(seen, 11);
    }

    #[test]
    fn key_up_replays_the_remaining_keys_and_silent_footages_add_nothing() {
        let mut b = chord(&[60, 64, 67], [8, 0, 0, 0, 0, 0, 0, 0, 0]);
        let full = *b.windows().0;
        b.key_up(64);
        let rest = chord(&[60, 67], [8, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(b.windows().0, rest.windows().0);
        assert_ne!(full, *b.windows().0);
        let off = chord(&[60], [0; 9]);
        assert!(off.windows().0.iter().all(|&w| w == 0.0));
    }

    /// VERIFIED: `DM 0xB44C9` of the ARM ascending run of keys 24..108 at `888888888` after the
    /// keys named (B3, `tools/organ_bass_state.py capture --model 0`), ending at 511/512.
    /// Needs the OS update file.
    #[test]
    fn g_follows_the_arm_run_up_to_its_ceiling() {
        let Some(image) = real_image() else { return };
        for (last, want) in [
            (30, 0.459_940),
            (38, 0.742_036),
            (46, 0.875_375),
            (57, 0.963_373),
            (62, 0.977_801),
            (70, 0.989_384),
            (80, 0.997_877),
            (108, 0.998_047),
        ] {
            let held: Vec<u8> = (24..=last).collect();
            let g = chord_of(&image.keys, &held, [8; 9]).g();
            assert!((g - want).abs() < 5e-6, "keys 24..={last}: {g} {want}");
        }
    }

    #[test]
    fn phi_is_the_identity_below_a_half_and_saturates() {
        assert!((phi(0.3) - 0.3).abs() < 1e-7);
        assert_eq!(phi(10.0), 511.0 / 512.0);
    }
}
