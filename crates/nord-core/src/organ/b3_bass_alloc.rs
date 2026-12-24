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
//! envelope tables, delays and weight factors come from the user's OS file
//! ([`super::b3_bass_tables`]); which wheels a key sounds and the drawbar levels are the tracked
//! captures `bass-real-keys.csv` and `bass-real-levels.csv`.
//!
//! VERIFIED: the writes equal the ARM's, word for word and voice for voice
//! (`tools/arm_bass_alloc_oracle.py`, research s4). The periodic tonewheel leakage the ARM adds to
//! the window words ([`super::b3_bass_leak`]) is off until [`BassAlloc::set_leak_mode`].

use super::b3_bass_leak::Leak;
use super::b3_bass_partials::{
    parse_keys, LevelTable, Partial, ENTRIES, FIRST_KEY, KEY_COUNT, PARTIALS,
};
use super::b3_bass_tables::{AllocTables, Entry, CONTACT_ROWS, ITEM_PARTIALS, WHEELS};
use crate::engine::TonewheelMode;

/// Words of window 1 and window 2.
const WINDOW_WORDS: [usize; 2] = [56, 68];

/// VERIFIED (research s1): DM addresses of the machine, layer A.
const GEN_BASE: u32 = 0x9_510A;
const WINDOW: [u32; 2] = [0x9_51F1, 0x9_5241];
const G_WORD: [u32; 2] = [0xB_44C9, 0xB_44CB];
const OUT_BUS: [u32; 2] = [0xB_45AE, 0xB_45B2];
const IDLE: u32 = 0xB_33C2;
const ENVELOPE: [u32; 2] = [0xB_33DE, 0xB_3660];
const RING_NOTE: u32 = 0xB_32E8;
const VOICE_A: u32 = 0x9_54E6;
const VOICE_B: u32 = 0x9_559C;
const VOICE_C: u32 = 0xB_4246;
/// First wheel of each item's window.
const ITEM_BASE: [usize; 2] = [0, 12];
pub(super) const VOICES: usize = 20;
/// Float 1.0, the ramp word of a Bass voice.
const ONE: u32 = 0x3F80_0000;
/// Soft clip limit of the item sum and the gain above it.
const CLIP: u32 = 0x780_0000;
const CLIPPED: u32 = 0x7F_C000;

/// Float word of the fixed point `value / 2^23` as the ARM sends it (truncated).
fn q23_word(value: i32) -> u32 {
    if value == 0 {
        return 0;
    }
    let mag = value.unsigned_abs();
    let n = 32 - mag.leading_zeros();
    let mant = if n <= 24 {
        mag << (24 - n)
    } else {
        mag >> (n - 24)
    };
    (u32::from(value < 0) << 31) | ((n + 103) << 23) | (mant & 0x7F_FFFF)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Voice {
    /// `(item, key, entry)` of the partial that holds the voice.
    owner: Option<(u8, u8, u8)>,
    alloc: u64,
    start: u64,
    end: u64,
    releasing: bool,
    /// Cleared when a release cancels the voice before it started.
    live: bool,
}

/// State of the ARM's Bass object.
#[derive(Debug, Clone)]
pub(super) struct BassAlloc {
    tables: AllocTables,
    keys: Vec<[Partial; PARTIALS]>,
    level_table: LevelTable,
    /// Current level of each entry.
    levels: [u32; PARTIALS],
    drawbars: (u8, u8),
    voices: [Voice; VOICES],
    /// Item key-down calls, selects the contact delay row.
    calls: usize,
    /// Envelope entry counters, attack and release.
    used: [usize; 2],
    /// Held writes on each wheel.
    held_wheel: [u8; WHEELS],
    acc: [[i32; WHEELS]; 2],
    total: [i32; 2],
    held: [bool; 128],
    leak: Leak,
}

impl BassAlloc {
    /// Parses the captured tables. Allocates here only (setup time).
    pub(super) fn new(tables: AllocTables) -> Self {
        let level_table = LevelTable::parse();
        let keys = parse_keys(&level_table);
        let leak = Leak::new(tables.leak.clone());
        let mut a = Self {
            tables,
            keys,
            level_table,
            levels: [0; PARTIALS],
            drawbars: (0, 0),
            voices: [Voice::default(); VOICES],
            calls: 0,
            used: [0; 2],
            held_wheel: [0; WHEELS],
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
        std::array::from_fn(|i| self.level_table.level(i, s, e))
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

    fn gen_word(&mut self, wheel: usize, down: bool, write: &mut impl FnMut(u32, u32)) {
        let n = &mut self.held_wheel[wheel];
        *n = if down {
            (*n + 1).min(99)
        } else {
            n.saturating_sub(1)
        };
        let t = &self.tables;
        let taken = i32::from(t.curve[usize::from(*n)]) * i32::from(t.b[wheel]);
        let weight = (0x7F00 - taken + 0x80) * i32::from(t.c[wheel]);
        write(GEN_BASE + wheel as u32, q23_word(weight));
    }

    fn gain(&self, item: usize, write: &mut impl FnMut(u32, u32)) {
        let total = self.total[item].max(0) as u32;
        let g = if total >= CLIP {
            CLIPPED
        } else {
            let seg = (total >> 23) as usize;
            let (frac, shift) = (total & 0x7F_FFFF, self.tables.soft_shift[seg]);
            let part = if shift > 0 {
                frac << shift.min(31)
            } else {
                frac >> (-shift).min(31)
            };
            self.tables.soft_base[seg].wrapping_add(part)
        };
        write(G_WORD[item], q23_word(g as i32));
    }

    /// The voice of a partial: its own, else the first finished one, else the newest allocation.
    fn pick(&self, owner: (u8, u8, u8), now: u64) -> usize {
        if let Some(i) = self.voices.iter().position(|v| v.owner == Some(owner)) {
            return i;
        }
        let mut newest = 0;
        for (i, v) in self.voices.iter().enumerate() {
            if now < v.alloc || now > v.end {
                return i;
            }
            if v.alloc > self.voices[newest].alloc {
                newest = i;
            }
        }
        newest
    }

    /// The next envelope entry of the attack or release table (round robin, counter first).
    fn entry(&mut self, release: bool) -> Entry {
        let table: &[Entry] = if release {
            &self.tables.release
        } else {
            &self.tables.attack
        };
        let slot = &mut self.used[usize::from(release)];
        *slot = (*slot + 1) % table.len();
        table[*slot]
    }

    /// Voice words of one partial; `level` is negative on a release.
    fn voice(
        &mut self,
        p: Partial,
        key: u8,
        level: i32,
        delay: u32,
        now: u64,
        write: &mut impl FnMut(u32, u32),
    ) {
        let owner = (p.item, key, p.entry);
        let release = level < 0;
        let word = |base: u32, i: usize, stride: usize| base + (stride * (i >> 1) + (i & 1)) as u32;
        if release {
            if let Some(i) = self.voices.iter().position(|v| v.owner == Some(owner)) {
                let v = &mut self.voices[i];
                if v.live && !v.releasing && now < v.start {
                    v.live = false;
                    write(word(VOICE_A, i, 10) + 8, IDLE);
                    return;
                }
            }
        }
        let i = self.pick(owner, now);
        let [offset, length, mask, scale, shift] = self.entry(release);
        let half = delay >> 1;
        let start = now + u64::from(half);
        self.voices[i] = Voice {
            owner: Some(owner),
            alloc: now,
            start,
            end: start + u64::from(length),
            releasing: release,
            live: true,
        };
        let (a, c) = (word(VOICE_A, i, 10), word(VOICE_C, i, 6));
        let scale = self.tables.level_scale[scale.min(9) as usize] as i32;
        let amp = -((level * scale) >> 8);
        write(a + 8, IDLE);
        write(c, mask);
        write(c + 4, shift + 8);
        write(a + 6, RING_NOTE + u32::from(p.wheel));
        write(a + 2, ENVELOPE[usize::from(release)] - 1 + offset + length);
        write(VOICE_B + i as u32, (half + (length >> 1)).wrapping_neg());
        write(a + 4, q23_word(amp));
        write(c + 2, (length >> 1).wrapping_sub(1));
        write(a, ONE);
        write(a + 8, OUT_BUS[usize::from(p.item)]);
    }

    /// Sends every voice to the idle bus and frees it, for a stage that stops running: release
    /// tails left in DM would sound when it runs again. ASSUMED: our own reset, not an ARM
    /// routine; the word is the one the ARM writes to cancel a voice.
    pub(super) fn silence(&mut self, write: &mut impl FnMut(u32, u32)) {
        for i in 0..VOICES {
            write(VOICE_A + (10 * (i >> 1) + (i & 1)) as u32 + 8, IDLE);
        }
        self.voices = [Voice::default(); VOICES];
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
                self.gen_word(usize::from(p.wheel), true, write);
                let level = self.amplitude(p);
                if level != 0 {
                    let (at, value) = self.add(p, level);
                    self.voice(p, key as u8, level, row[sounding], now, write);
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
                    self.voice(p, key as u8, -level, delay, now, write);
                    write(at, value);
                    sounding += 1;
                }
                self.gen_word(usize::from(p.wheel), false, write);
            }
            self.gain(usize::from(item), write);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::q23_word;

    #[test]
    fn q23_words_are_the_float_of_the_fixed_point_value() {
        assert_eq!(q23_word(0), 0);
        assert_eq!(f32::from_bits(q23_word(1 << 23)), 1.0);
        assert_eq!(f32::from_bits(q23_word(-(1 << 22))), -0.5);
        assert_eq!(q23_word(99_360), (99_360.0f32 / 8_388_608.0).to_bits());
        assert_eq!(q23_word(0x7F_FFFF), 0x3F7F_FFFE);
    }
}

#[cfg(test)]
#[path = "b3_bass_alloc_tests.rs"]
mod key_tests;
