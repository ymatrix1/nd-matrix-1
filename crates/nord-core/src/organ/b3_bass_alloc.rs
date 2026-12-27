//! Note-on and note-off of the B3 Bass as the ARM does them: window sums, generator weights,
//! output gain and one envelope **voice** per partial.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Research:
//! `docs/research/organ-bass-allocator.md`. Port of `0xC00BF890` (key-down), `0xC00BF610`
//! (key-up) and `0xC00BEA08` (one partial, voice allocator). Nothing here allocates after
//! [`BassAlloc::new`].
//!
//! A voice hides the step of a window weight: on a key-down it subtracts the new weight and lets
//! it go after a contact delay, on a key-up it adds the removed weight back and lets it decay. The
//! envelope tables, delays, weight factors and partial tapers come from the user's OS file
//! ([`super::b3_bass_tables`]); which wheels a key sounds is the tracked positions file
//! `bass-real-keys.csv` and the drawbar levels are a law ([`super::b3_bass_partials`]).
//!
//! VERIFIED: the writes equal the ARM's, word for word and voice for voice
//! (`tools/arm_bass_alloc_oracle.py`, research s4). The periodic tonewheel leakage the ARM adds to
//! the window words ([`super::b3_bass_leak`]) is off until [`BassAlloc::set_leak_mode`].

use super::b3_bass_leak::Leak;
use super::b3_bass_partials::{
    level, parse_keys, Partial, ENTRIES, FIRST_KEY, KEY_COUNT, PARTIALS,
};
use super::b3_bass_tables::{AllocTables, CONTACT_ROWS, ITEM_PARTIALS, WHEELS};
use super::b3_voice_pool::{q23_word, soft_word, VoicePool, G_WORD, WINDOW};
use crate::engine::TonewheelMode;

/// Words of window 1 and window 2.
const WINDOW_WORDS: [usize; 2] = [56, 68];
/// First wheel of each item's window.
const ITEM_BASE: [usize; 2] = [0, 12];
/// Soft clip limit of the item sum and the gain above it.
const CLIPPED: u32 = 0x7F_C000;

/// The generator weight word of `wheel` with `held` writes on it (`curve`, `b` and `c` of the
/// tables; B3 and B3 Bass models alike).
pub(super) fn gen_weight(t: &AllocTables, wheel: usize, held: u8) -> u32 {
    let taken = i32::from(t.curve[usize::from(held)]) * i32::from(t.b[wheel]);
    q23_word((0x7F00 - taken + 0x80) * i32::from(t.c[wheel]))
}

/// State of the ARM's Bass object.
#[derive(Debug, Clone)]
pub(super) struct BassAlloc {
    tables: AllocTables,
    keys: Vec<[Partial; PARTIALS]>,
    /// Current level of each entry.
    levels: [u32; PARTIALS],
    drawbars: (u8, u8),
    pool: VoicePool,
    /// Item key-down calls, selects the contact delay row.
    calls: usize,
    acc: [[i32; WHEELS]; 2],
    total: [i32; 2],
    held: [bool; 128],
    leak: Leak,
}

impl BassAlloc {
    /// Joins the key positions with the tables of the file. Allocates here only (setup time).
    pub(super) fn new(tables: AllocTables) -> Self {
        let keys = parse_keys(&tables.taper);
        let leak = Leak::new(tables.leak.clone());
        let mut a = Self {
            tables,
            keys,
            levels: [0; PARTIALS],
            drawbars: (0, 0),
            pool: VoicePool::new(),
            calls: 0,
            acc: [[0; WHEELS]; 2],
            total: [0; 2],
            held: [false; 128],
            leak,
        };
        a.levels = a.levels_at(8, 8);
        a.drawbars = (8, 8);
        a
    }

    fn levels_at(&self, sixteen: u8, eight: u8) -> [u32; PARTIALS] {
        let (s, e) = (usize::from(sixteen.min(8)), usize::from(eight.min(8)));
        std::array::from_fn(|i| level(i, s, e))
    }

    /// Fixed point weight of a partial at the current levels.
    fn amplitude(&self, p: Partial) -> i32 {
        let flat = ENTRIES[0] * usize::from(p.item) + usize::from(p.entry);
        (((256 * u32::from(p.taper)) >> 4) * self.levels[flat]) as i32
    }

    /// Positions of the 16' and 8' drawbars. A change under held keys rewrites the window words
    /// and gains with the new levels and starts no voice.
    ///
    /// VERIFIED (run, research s3): the ARM level update rewrites the sums of held keys that way.
    /// Check: `tools/arm_bass_alloc_oracle.py --drawbars` (6 rewrites under held keys equal).
    pub(super) fn set_drawbars(
        &mut self,
        sixteen: u8,
        eight: u8,
        write: &mut impl FnMut(u32, u32),
    ) {
        if self.drawbars == (sixteen, eight) {
            return;
        }
        self.drawbars = (sixteen, eight);
        self.levels = self.levels_at(sixteen, eight);
        if !self.held.iter().any(|&h| h) {
            return;
        }
        self.acc = [[0; WHEELS]; 2];
        self.total = [0; 2];
        for key in FIRST_KEY..FIRST_KEY + KEY_COUNT {
            if !self.held[key] {
                continue;
            }
            for p in self.keys[key - FIRST_KEY] {
                let level = self.amplitude(p);
                self.add(p, level);
            }
        }
        for item in 0..2 {
            for (at, &sum) in self.acc[item][..WINDOW_WORDS[item]].iter().enumerate() {
                let word = sum.wrapping_add(self.leak.of(item, at));
                write(WINDOW[item] + at as u32, q23_word(word));
            }
            self.gain(item, write);
        }
        self.leak.mark();
    }

    /// Tonewheel Mode of the leakage, [`TonewheelMode::Clean`] (the default) for none.
    pub(super) fn set_leak_mode(&mut self, mode: TonewheelMode) {
        self.leak.set_mode(mode);
    }

    /// The clock of the periodic leakage, at tick `now`.
    pub(super) fn tick(&mut self, now: u64, write: &mut impl FnMut(u32, u32)) {
        if self.leak.due(now) {
            self.run_leak(write);
        }
    }

    /// One run of the leakage routine over both items.
    pub(super) fn run_leak(&mut self, write: &mut impl FnMut(u32, u32)) {
        for item in 0..2 {
            let acc = &self.acc[item][..WINDOW_WORDS[item]];
            self.leak.run(item, ITEM_BASE[item], acc, |at, v| {
                write(WINDOW[item] + at as u32, q23_word(v))
            });
        }
    }

    fn add(&mut self, p: Partial, level: i32) -> (u32, u32) {
        let item = usize::from(p.item);
        let at = usize::from(p.wheel) - ITEM_BASE[item];
        self.acc[item][at] += level;
        self.total[item] += level;
        let word = self.acc[item][at].wrapping_add(self.leak.of(item, at));
        (WINDOW[item] + at as u32, q23_word(word))
    }

    fn gain(&self, item: usize, write: &mut impl FnMut(u32, u32)) {
        let t = &self.tables;
        let word = soft_word(self.total[item], &t.soft_shift, &t.soft_base, 23, CLIPPED);
        write(G_WORD[item], word);
    }

    /// Silences every voice, for a stage that stops running ([`VoicePool::silence`]).
    pub(super) fn silence(&mut self, write: &mut impl FnMut(u32, u32)) {
        self.pool.silence(write);
    }

    /// Key-down of `key` at tick `now` (24 kHz). A held or unknown key writes nothing.
    pub(super) fn key_on(&mut self, key: usize, now: u64, write: &mut impl FnMut(u32, u32)) {
        if !(FIRST_KEY..FIRST_KEY + KEY_COUNT).contains(&key) || self.held[key] {
            self.calls += 2;
            return;
        }
        self.held[key] = true;
        self.leak.mark();
        let partials = self.keys[key - FIRST_KEY];
        for item in 0..2u8 {
            let row: [u32; ITEM_PARTIALS] = self.tables.contact[self.calls % CONTACT_ROWS];
            let mut sounding = 0;
            for p in partials.into_iter().filter(|p| p.item == item) {
                self.pool
                    .gen_word(&self.tables, usize::from(p.wheel), true, write);
                let level = self.amplitude(p);
                if level != 0 {
                    let (at, value) = self.add(p, level);
                    self.pool
                        .partial(&self.tables, p, key as u8, level, row[sounding], now, write);
                    write(at, value);
                    sounding += 1;
                }
            }
            self.gain(usize::from(item), write);
            self.calls += 1;
        }
    }

    /// Key-up of `key` at tick `now`.
    pub(super) fn key_off(&mut self, key: usize, now: u64, write: &mut impl FnMut(u32, u32)) {
        if key >= self.held.len() || !self.held[key] {
            return;
        }
        self.held[key] = false;
        self.leak.mark();
        let partials = self.keys[key - FIRST_KEY];
        for item in 0..2u8 {
            let mut sounding = 0;
            for p in partials.into_iter().filter(|p| p.item == item) {
                let level = self.amplitude(p);
                if level != 0 {
                    let (at, value) = self.add(p, -level);
                    let delay = self.tables.release_delay[sounding];
                    self.pool
                        .partial(&self.tables, p, key as u8, -level, delay, now, write);
                    write(at, value);
                    sounding += 1;
                }
                self.pool
                    .gen_word(&self.tables, usize::from(p.wheel), false, write);
            }
            self.gain(usize::from(item), write);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gain of an empty item and of one past the soft clip.
    #[test]
    fn the_item_gain_runs_from_zero_to_the_clip() {
        let mut a = BassAlloc::new(AllocTables::synthetic());
        let mut words = Vec::new();
        a.gain(0, &mut |at, v| words.push((at, v)));
        a.total[0] = i32::MAX;
        a.gain(0, &mut |at, v| words.push((at, v)));
        assert_eq!(
            words,
            [(G_WORD[0], 0), (G_WORD[0], q23_word(CLIPPED as i32))]
        );
    }
}

#[cfg(test)]
#[path = "b3_bass_alloc_tests.rs"]
mod key_tests;
