//! Generator weights of the B3 Bass (model 5): `DM 0x95122 + (note - 36)`, the factor of the ring
//! `ring = wheel x weight`.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Research: `docs/research/organ-farfisa-bass.md`
//! s12, tool `tools/organ_bass_gen.py`. The ARM key-down writes one weight word per footage item
//! (drawbar items and percussion items) and wheel. The value is a pure function of the wheel and of
//! the number `n` of earlier writes to that wheel that are still held:
//!
//! `weight(note, n) = T[note][n]`, `T[note][0]` = the first-write amplitude `A` ([`super::b3_keys`]).
//! The words are computed from the tables of the user's OS update file
//! ([`super::b3_bass_alloc::gen_weight`], wheel `note - 12`, held writes 0 for `n = 0`, else
//! `n + 1`; D128). The committed CSV holds only which wheels a key writes, and how often.
//!
//! VERIFIED: the words computed from the v1.66 and the v1.68 update file equal the 935 `T`
//! words captured on OS v1.66 (`tests::the_file_gives_the_captured_words`;
//! `tools/organ_bass_gen.py capture`).
//!
//! A key-up removes the writes of the key one by one and leaves `T[note][held - 1]` (`T[note][0]`
//! when no other key holds the wheel, the window weights are then zero).

use super::b3_bass_alloc::gen_weight;
use super::b3_bass_tables::AllocTables;

const CSV: &str = include_str!("../../../../docs/research/data/bass-gen-weights.csv");
/// First wheel note of the table (`DM 0x95122`); the words of notes 24..36 are zero in the image
/// (VERIFIED, `tests::the_words_below_the_first_note_are_zero_in_the_image`).
const FIRST_NOTE: usize = 36;
const NOTES: usize = 79; // notes 36..=114
const FIRST_KEY: usize = 24;
const KEYS: usize = 85; // keys 24..=108. Check: `the_file_gives_the_captured_words`.
/// VERIFIED (the same test): wheel of a note in the generator weight routine is `note - 12`.
const WHEEL_BELOW_NOTE: usize = 12;

/// Table `T[note][n]` and the writes per wheel of one key-down, parsed once at construction.
#[derive(Debug, Clone)]
pub(super) struct GenWeights {
    /// `table[note - 36][n]`.
    table: Vec<Vec<f32>>,
    /// `(note, writes)` of the key-down of key `24 + i`.
    keys: Vec<Vec<(u8, u8)>>,
    /// Held writes per wheel note.
    held: [u16; 128],
}

impl GenWeights {
    /// Parses the write positions and computes `T` from the tables of the file. Allocates here
    /// only (setup time).
    pub(super) fn new(tables: &AllocTables) -> Self {
        let mut keys = vec![Vec::new(); KEYS];
        let mut writes = [0u8; NOTES];
        for line in CSV.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            if f.len() != 4 || f[0] != "k" {
                continue;
            }
            let (key, note) = (
                f[1].parse::<usize>().unwrap_or(0),
                f[2].parse::<usize>().unwrap_or(0),
            );
            let count = f[3].parse::<u8>().unwrap_or(0);
            keys[key - FIRST_KEY].push((note as u8, count));
            writes[note - FIRST_NOTE] += count;
        }
        let table = (0..NOTES)
            .map(|i| {
                let wheel = FIRST_NOTE + i - WHEEL_BELOW_NOTE;
                (0..writes[i])
                    .map(|n| {
                        let held = if n == 0 { 0 } else { n + 1 };
                        f32::from_bits(gen_weight(tables, wheel, held))
                    })
                    .collect()
            })
            .collect();
        Self {
            table,
            keys,
            held: [0; 128],
        }
    }

    fn row(key: usize) -> Option<usize> {
        key.checked_sub(FIRST_KEY).filter(|&i| i < KEYS)
    }

    /// Key-down: the writes of the key join the held counts of their wheels.
    pub(super) fn key_down(&mut self, key: usize) {
        if let Some(i) = Self::row(key) {
            for &(note, n) in &self.keys[i] {
                self.held[usize::from(note)] += u16::from(n);
            }
        }
    }

    /// Key-up: the writes of the key leave the held counts.
    pub(super) fn key_up(&mut self, key: usize) {
        if let Some(i) = Self::row(key) {
            for &(note, n) in &self.keys[i] {
                let h = &mut self.held[usize::from(note)];
                *h = h.saturating_sub(u16::from(n));
            }
        }
    }

    /// `T[note][1] / T[note][0]`: how far one more write of a wheel lowers its amplitude (1 for a
    /// wheel the table does not repeat).
    pub(super) fn repeat_ratio(&self, note: usize) -> f32 {
        note.checked_sub(FIRST_NOTE)
            .and_then(|i| self.table.get(i))
            .and_then(|row| Some(row.get(1)? / row.first()?))
            .unwrap_or(1.0)
    }

    /// Weight word of wheel `note` (0 while no held key writes the wheel).
    pub(super) fn weight(&self, note: usize) -> f32 {
        let held = usize::from(self.held[note.min(127)]);
        note.checked_sub(FIRST_NOTE)
            .and_then(|i| self.table.get(i))
            .and_then(|row| row.get(held.checked_sub(1)?))
            .copied()
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weights() -> GenWeights {
        GenWeights::new(&AllocTables::synthetic())
    }

    fn chord(keys: &[usize]) -> GenWeights {
        let mut g = weights();
        for &k in keys {
            g.key_down(k);
        }
        g
    }

    #[test]
    fn a_row_holds_one_word_per_write_of_its_wheel() {
        let (g, t) = (weights(), AllocTables::synthetic());
        assert_eq!(g.table.len(), NOTES);
        assert_eq!(g.table.iter().map(Vec::len).sum::<usize>(), 935);
        let row = &g.table[72 - FIRST_NOTE];
        assert_eq!(row[0].to_bits(), gen_weight(&t, 60, 0));
        assert_eq!(row[1].to_bits(), gen_weight(&t, 60, 2));
        assert_eq!(g.repeat_ratio(72), row[1] / row[0]);
        assert_eq!(g.repeat_ratio(12), 1.0);
    }

    #[test]
    fn weights_depend_on_the_key_set_not_on_the_order() {
        let (a, b) = (chord(&[60, 64, 67]), chord(&[67, 60, 64]));
        for note in 36..=114 {
            assert_eq!(a.weight(note), b.weight(note));
        }
    }

    #[test]
    fn key_up_restores_the_weights_of_the_remaining_keys() {
        let mut g = chord(&[60, 64, 67]);
        g.key_up(64);
        let rest = chord(&[60, 67]);
        for note in 36..=114 {
            assert_eq!(g.weight(note), rest.weight(note), "{note}");
        }
        g.key_up(60);
        g.key_up(67);
        assert_eq!(g.weight(88), 0.0);
    }

    #[test]
    fn more_keys_never_raise_a_wheel_weight() {
        let all: Vec<usize> = (24..=108).collect();
        let (one, g) = (chord(&[60]), chord(&all));
        assert!(g.weight(60) < one.weight(60));
        assert_eq!(g.weight(20), 0.0);
        assert_eq!(g.weight(200), 0.0);
    }

    /// FNV-1a 64 of the removed capture's 935 words, note then write order (a check value, not
    /// firmware content).
    const CAPTURE_FNV: u64 = 0x8b96_33cf_0b87_d9a1;

    /// Runs only where an OS update file is present (`NS4_WAVE_TABLES`, never committed).
    #[test]
    fn the_file_gives_the_captured_words() {
        let Some(image) = super::super::b3_bass_fw::from_env().expect("usable file") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let bytes: Vec<u8> = GenWeights::new(&image.alloc)
            .table
            .iter()
            .flatten()
            .flat_map(|w| w.to_bits().to_le_bytes())
            .collect();
        assert_eq!(crate::firmware_setting::fnv1a64(&bytes), CAPTURE_FNV);
    }

    /// The image holds zero below the first note of the table (notes 24..36).
    #[test]
    fn the_words_below_the_first_note_are_zero_in_the_image() {
        let Some(sram) = super::super::vox_data::image_pno_sram() else {
            return;
        };
        for note in FIRST_KEY..FIRST_NOTE {
            let at = 0x9_5122 - (FIRST_NOTE - note) as u32;
            assert_eq!(crate::dsp_image::ldr::dm_word(&sram, at), 0, "note {note}");
        }
    }
}
