//! Note-on and note-off of the B3 (model 0) as the ARM does them: the drawbar item and the
//! percussion item, their window sums, generator weights, output gains, envelope voices,
//! percussion trigger and gate (`--b3-voice-alloc on`).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Research:
//! `docs/research/organ-b3-voice-alloc.md`. Port of `0xC00BF890` (key-down), `0xC00BF610`
//! (key-up) and `0xC00BAAE4` (gain); the voices are [`super::b3_voice_pool`]. Nothing here
//! allocates after [`B3Alloc::new`].
//!
//! VERIFIED: the writes of key events equal the ARM's, word for word and voice for voice, with
//! percussion off, on the 2nd and on the 3rd harmonic (`tools/arm_b3_alloc_oracle.py`). Not ported:
//! the periodic tonewheel leakage the ARM adds to the window words.

use super::b3_bass_partials::Partial;
use super::b3_bass_tables::{AllocTables, CONTACT_ROWS, ITEM_PARTIALS};
use super::b3_fw_key_tables::KeyTables;
use super::b3_fw_keys::{CSV, W1_WORDS};
use super::b3_key_alloc_tables::KeyAllocTables;
use super::b3_voice_pool::{q23_word, soft_word, VoicePool, G_WORD, WINDOW};
use super::drawbar::FIRMWARE_DRAWBAR_CURVE;

/// Keys with partials, `24..=108`.
///
/// VERIFIED: wheels and tapers of keys 24..=108 equal the booted ARM item (research s2).
/// Checks: `the_fixed_script_writes_what_the_arm_writes`, `tools/arm_b3_alloc_oracle.py`.
const FIRST_KEY: usize = 24;
const KEY_COUNT: usize = 85;
/// Words of each window; word 0 is wheel 24.
///
/// VERIFIED: the window writes equal the ARM's (`the_fixed_script_writes_what_the_arm_writes`).
const WORDS: usize = W1_WORDS;
/// VERIFIED: the range the ARM folds the percussion wheels into, as [`fold`].
/// Checks: `the_fixed_script_writes_what_the_arm_writes`, `tools/arm_b3_alloc_oracle.py`.
const FIRST_WHEEL: i32 = 24;
/// VERIFIED: as [`FIRST_WHEEL`].
/// Checks: `the_fixed_script_writes_what_the_arm_writes`, `tools/arm_b3_alloc_oracle.py`.
const TOP_WHEEL: i32 = 102;
/// Semitones of the 3rd harmonic above the 2nd.
///
/// VERIFIED: the percussion wheels of the ARM for keys 24..=108
/// (`key_tests::all_keys_down_and_up_write_and_hold_what_the_arm_does`); research s2 read all 128.
const THIRD: i32 = 7;
/// Level of the selected percussion partial.
///
/// VERIFIED: percussion levels `[127, 0]` or `[0, 127]` (research s2, `tools/arm_b3_alloc_oracle.py`).
const PERC_LEVEL: u32 = 127;
/// VERIFIED (research s3): the percussion item's contact delays come this many ticks later.
/// Check: `the_percussion_contact_delay_is_the_immediate_of_the_key_down`.
pub(super) const PERC_DELAY: u32 = 100;
/// VERIFIED (research s3): gain above the soft clip of the drawbar item and of the percussion one.
/// Check: `the_soft_clip_gains_are_literals_of_the_gain_routine`.
pub(super) const CLIPPED: [u32; 2] = [0x7F_C000, 0x75_FE00];
/// Percussion gate (`DM 0xB44C2`): 0 from the first key, this word after the last key-up (D465).
///
/// VERIFIED: the gate writes equal the ARM's (`tools/arm_b3_alloc_oracle.py`).
pub(super) const GATE: u32 = 0xB_44C2;
/// VERIFIED: as [`GATE`].
/// Check: `the_fixed_script_writes_what_the_arm_writes`.
pub(super) const GATE_RELEASED: u32 = 0x3400_0000;

/// A percussion wheel folded by octaves into `24..=102`.
///
/// VERIFIED: the 2nd (`key`) and 3rd (`key + 7`) harmonic wheels of keys 24..=108 equal the ARM's
/// (`key_tests::all_keys_down_and_up_write_and_hold_what_the_arm_does`); research s2 read all 128.
fn fold(mut wheel: i32) -> u8 {
    while wheel < FIRST_WHEEL {
        wheel += 12;
    }
    while wheel > TOP_WHEEL {
        wheel -= 12;
    }
    wheel as u8
}

/// The partials of one key: nine drawbars and the two percussion harmonics.
#[derive(Debug, Clone, Copy, Default)]
struct Key {
    drawbar: [Partial; ITEM_PARTIALS],
    percussion: [Partial; 2],
}

/// The keys of the OS file's tapers: drawbar wheels from the captured window positions.
fn keys_of(tables: &KeyTables) -> Vec<Key> {
    let mut keys: Vec<Key> = (0..KEY_COUNT)
        .map(|k| {
            let key = FIRST_KEY + k;
            let wheels = [fold(key as i32), fold(key as i32 + THIRD)];
            Key {
                drawbar: [Partial::default(); ITEM_PARTIALS],
                percussion: std::array::from_fn(|h| Partial {
                    item: 1,
                    entry: h as u8,
                    wheel: wheels[h],
                    taper: tables.percussion_byte(key, h == 1),
                }),
            }
        })
        .collect();
    for line in CSV.lines().skip(1) {
        let f: Vec<usize> = line.split(',').filter_map(|v| v.parse().ok()).collect();
        let [key, foot, 1, index] = f[..] else {
            continue;
        };
        let Some(k) = key.checked_sub(FIRST_KEY).and_then(|k| keys.get_mut(k)) else {
            continue;
        };
        if let Some(p) = k.drawbar.get_mut(foot) {
            *p = Partial {
                item: 0,
                entry: foot as u8,
                wheel: (index as i32 + FIRST_WHEEL) as u8,
                taper: tables.drawbar_byte(key, foot),
            };
        }
    }
    keys
}

/// State of the ARM's B3 key objects.
#[derive(Debug, Clone)]
pub(super) struct B3Alloc {
    tables: AllocTables,
    b3: KeyAllocTables,
    keys: Vec<Key>,
    pub(super) pool: VoicePool,
    /// Item key-down calls: selects the partial order and the contact delay row.
    calls: usize,
    drawbars: [u8; ITEM_PARTIALS],
    percussion: bool,
    third: bool,
    acc: [[i32; WORDS]; 2],
    total: [i32; 2],
    held: [bool; 128],
    perc_held: [bool; 128],
}

impl B3Alloc {
    /// Builds the key table. Allocates here only (setup time).
    pub(super) fn new(tables: AllocTables, b3: KeyAllocTables, keys: &KeyTables) -> Self {
        Self {
            tables,
            b3,
            keys: keys_of(keys),
            pool: VoicePool::new(),
            calls: 0,
            drawbars: [8; ITEM_PARTIALS],
            percussion: false,
            third: false,
            acc: [[0; WORDS]; 2],
            total: [0; 2],
            held: [false; 128],
            perc_held: [false; 128],
        }
    }

    /// Level of a partial's entry: the drawbar curve, or the chosen percussion harmonic.
    fn level(&self, p: Partial) -> u32 {
        if p.item == 0 {
            let position = self.drawbars[usize::from(p.entry)].min(8);
            u32::from(FIRMWARE_DRAWBAR_CURVE[usize::from(position)])
        } else if usize::from(p.entry) == usize::from(self.third) {
            PERC_LEVEL
        } else {
            0
        }
    }

    /// Fixed point window weight of a partial at the current levels.
    fn amplitude(&self, p: Partial) -> i32 {
        (((256 * u32::from(p.taper)) >> 4) * self.level(p)) as i32
    }

    /// Adds `level` to the partial's sum and returns its window write.
    fn add(&mut self, p: Partial, level: i32) -> (u32, u32) {
        let item = usize::from(p.item);
        let at = (usize::from(p.wheel) - FIRST_WHEEL as usize).min(WORDS - 1);
        self.acc[item][at] += level;
        self.total[item] += level;
        (WINDOW[item] + at as u32, q23_word(self.acc[item][at]))
    }

    fn gain(&self, item: usize, write: &mut impl FnMut(u32, u32)) {
        let t = &self.tables;
        let total = self.total[item];
        let word = if item == 0 {
            soft_word(total, &t.soft_shift, &t.soft_base, 23, CLIPPED[0])
        } else {
            soft_word(
                total,
                &self.b3.perc_shift,
                &self.b3.perc_base,
                21,
                CLIPPED[1],
            )
        };
        write(G_WORD[item], word);
    }

    /// Drawbar positions and percussion settings. A change under held keys rewrites the windows
    /// and gains with the new levels and starts no voice.
    ///
    /// VERIFIED for a drawbar change: the windows and gains equal the ARM's level update
    /// (`tools/arm_b3_alloc_oracle.py --golden-change`,
    /// `key_tests::a_drawbar_change_under_held_keys_leaves_the_arm_words`). ASSUMED for the percussion:
    /// a harmonic change does the same, switching it off releases its item and wheel counts with no
    /// voice, and switching it on takes effect at the next key-down (ARM probe with held 60, 64:
    /// 2nd->3rd sent 160 PNO window writes and changed 1 voice record; ON->OFF and OFF->ON each
    /// sent 160 PNO writes with 0 voice records changed).
    pub(super) fn set_registration(
        &mut self,
        drawbars: &[u8; ITEM_PARTIALS],
        percussion: bool,
        third: bool,
        write: &mut impl FnMut(u32, u32),
    ) {
        if (*drawbars, percussion, third) == (self.drawbars, self.percussion, self.third) {
            return;
        }
        let dropped = self.percussion && !percussion && self.perc_held.contains(&true);
        let moved = *drawbars != self.drawbars || (percussion && third != self.third);
        (self.drawbars, self.percussion, self.third) = (*drawbars, percussion, third);
        if dropped {
            // the held writes of the dropped item, or its wheels stay counted for good
            for k in 0..KEY_COUNT {
                if self.perc_held[FIRST_KEY + k] {
                    for p in self.keys[k].percussion {
                        self.pool
                            .gen_word(&self.tables, usize::from(p.wheel), false, write);
                    }
                }
            }
            self.perc_held = [false; 128];
            write(GATE, GATE_RELEASED);
        }
        if !(dropped || moved && self.held.contains(&true)) {
            return;
        }
        self.acc = [[0; WORDS]; 2];
        self.total = [0; 2];
        for k in 0..KEY_COUNT {
            let key = self.keys[k];
            if self.held[FIRST_KEY + k] {
                for p in key.drawbar {
                    self.add(p, self.amplitude(p));
                }
            }
            if self.perc_held[FIRST_KEY + k] {
                for p in key.percussion {
                    self.add(p, self.amplitude(p));
                }
            }
        }
        for (item, &window) in WINDOW.iter().enumerate() {
            if item == 1 && !(percussion || dropped) {
                continue;
            }
            for (at, &sum) in self.acc[item].iter().enumerate() {
                write(window + at as u32, q23_word(sum));
            }
            self.gain(item, write);
        }
    }

    /// The partials of a key-down, in `order`: generator weight, then voice and window word of
    /// each sounding one. `extra` is added to the contact delay.
    fn partials_on(
        &mut self,
        order: impl Iterator<Item = Partial>,
        key: u8,
        extra: u32,
        now: u64,
        write: &mut impl FnMut(u32, u32),
    ) {
        let row = self.tables.contact[self.calls % CONTACT_ROWS];
        let mut sounding = 0;
        for p in order {
            self.pool
                .gen_word(&self.tables, usize::from(p.wheel), true, write);
            let level = self.amplitude(p);
            if level != 0 {
                let (at, value) = self.add(p, level);
                let delay = extra + row[sounding.min(ITEM_PARTIALS - 1)];
                self.pool
                    .partial(&self.tables, p, key, level, delay, now, write);
                write(at, value);
                sounding += 1;
            }
        }
    }

    fn partials_off(
        &mut self,
        partials: &[Partial],
        key: u8,
        now: u64,
        write: &mut impl FnMut(u32, u32),
    ) {
        let mut sounding = 0;
        for &p in partials {
            let level = self.amplitude(p);
            if level != 0 {
                let (at, value) = self.add(p, -level);
                let delay = self.tables.release_delay[sounding.min(ITEM_PARTIALS - 1)];
                self.pool
                    .partial(&self.tables, p, key, -level, delay, now, write);
                write(at, value);
                sounding += 1;
            }
            self.pool
                .gen_word(&self.tables, usize::from(p.wheel), false, write);
        }
    }

    /// Key-down of `key` at tick `now` (24 kHz). A key outside `24..=108` writes nothing.
    pub(super) fn key_on(&mut self, key: usize, now: u64, write: &mut impl FnMut(u32, u32)) {
        let Some(k) = key
            .checked_sub(FIRST_KEY)
            .and_then(|k| self.keys.get(k).copied())
        else {
            return;
        };
        if self.held[key] {
            self.gain(0, write);
        } else {
            self.held[key] = true;
            let row = self.b3.order[self.calls % CONTACT_ROWS];
            let order = row.into_iter().map(|e| k.drawbar[usize::from(e)]);
            self.partials_on(order, key as u8, 0, now, write);
            self.gain(0, write);
        }
        self.calls += 1;
        if !self.percussion {
            return;
        }
        if self.perc_held[key] {
            self.gain(1, write);
        } else {
            if !self.perc_held.contains(&true) {
                self.pool.trigger(&self.tables, now, write);
                write(GATE, 0);
            }
            self.perc_held[key] = true;
            self.partials_on(k.percussion.into_iter(), key as u8, PERC_DELAY, now, write);
            self.gain(1, write);
        }
        self.calls += 1;
    }

    /// Key-up of `key` at tick `now`.
    pub(super) fn key_off(&mut self, key: usize, now: u64, write: &mut impl FnMut(u32, u32)) {
        let Some(k) = key
            .checked_sub(FIRST_KEY)
            .and_then(|k| self.keys.get(k).copied())
        else {
            return;
        };
        if self.held[key] {
            self.held[key] = false;
            self.partials_off(&k.drawbar, key as u8, now, write);
            self.gain(0, write);
        }
        if self.perc_held[key] {
            self.perc_held[key] = false;
            self.partials_off(&k.percussion, key as u8, now, write);
            self.gain(1, write);
            if !self.perc_held.contains(&true) {
                write(GATE, GATE_RELEASED);
            }
        }
    }

    /// Silences every voice, for a stage that stops running ([`VoicePool::silence`]).
    pub(super) fn silence(&mut self, write: &mut impl FnMut(u32, u32)) {
        self.pool.silence(write);
    }
}

#[cfg(test)]
mod tests {
    use super::fold;

    #[test]
    fn percussion_wheels_fold_into_the_generator_range() {
        assert_eq!(
            [0, 24, 67, 102, 103, 115].map(fold),
            [24, 24, 67, 102, 91, 91]
        );
    }
}

#[cfg(test)]
#[path = "b3_key_alloc_tests.rs"]
mod key_tests;
