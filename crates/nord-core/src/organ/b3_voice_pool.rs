//! The ARM's 20 envelope voices and generator weight counts, shared by the Bass key routines
//! ([`super::b3_bass_alloc`]) and the B3 ones ([`super::b3_key_alloc`]).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Research: `docs/research/organ-bass-allocator.md`
//! and `docs/research/organ-b3-voice-alloc.md`. Port of `0xC00BEA08` (one partial, voice
//! allocator) and `0xC00AFC18` (percussion trigger). Nothing here allocates.

use super::b3_bass_alloc::gen_weight;
use super::b3_bass_partials::Partial;
use super::b3_bass_tables::{AllocTables, Entry, WHEELS};

/// VERIFIED (research s1): DM addresses of the machine, layer A.
/// Check: `the_fixed_script_writes_what_the_arm_writes`.
pub(super) const GEN_BASE: u32 = 0x9_510A;
pub(super) const WINDOW: [u32; 2] = [0x9_51F1, 0x9_5241];
pub(super) const G_WORD: [u32; 2] = [0xB_44C9, 0xB_44CB];
pub(super) const OUT_BUS: [u32; 2] = [0xB_45AE, 0xB_45B2];
pub(super) const IDLE: u32 = 0xB_33C2;
const ENVELOPE: [u32; 2] = [0xB_33DE, 0xB_3660];
const RING_NOTE: u32 = 0xB_32E8;
pub(super) const VOICE_A: u32 = 0x9_54E6;
const VOICE_B: u32 = 0x9_559C;
const VOICE_C: u32 = 0xB_4246;
pub(super) const VOICES: usize = 20;
/// Float 1.0, the ramp word of a voice.
const ONE: u32 = 0x3F80_0000;
/// VERIFIED (`organ-b3-voice-alloc.md` s3): bus and level of the percussion trigger voice.
/// Check: `the_fixed_script_writes_what_the_arm_writes`.
const TRIGGER_BUS: u32 = 0xB_45B6;
const TRIGGER_LEVEL: i32 = 1 << 16;

/// Float word of the fixed point `value / 2^23` as the ARM sends it (truncated).
pub(super) fn q23_word(value: i32) -> u32 {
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

/// The soft clip of an output gain: segment `total >> bits`, its base plus the shifted rest, and
/// `clipped` from the end of the last segment on.
pub(super) fn soft_word(total: i32, shift: &[i32], base: &[u32], bits: u32, clipped: u32) -> u32 {
    let total = total.max(0) as u32;
    let seg = (total >> bits) as usize;
    let (Some(&shift), Some(&base)) = (shift.get(seg), base.get(seg)) else {
        return q23_word(clipped as i32);
    };
    let frac = total & ((1 << bits) - 1);
    let part = if shift > 0 {
        frac << shift.min(31)
    } else {
        frac >> (-shift).min(31)
    };
    q23_word(base.wrapping_add(part) as i32)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Voice {
    /// `(item, key, entry)` of the partial that holds the voice.
    pub(super) owner: Option<(u8, u8, u8)>,
    pub(super) alloc: u64,
    pub(super) start: u64,
    pub(super) end: u64,
    pub(super) releasing: bool,
    /// Cleared when a release cancels the voice before it started.
    pub(super) live: bool,
}

/// Owner of the percussion trigger voice: no partial has it.
const TRIGGER_OWNER: (u8, u8, u8) = (u8::MAX, u8::MAX, u8::MAX);

/// The voices, the envelope counters and the held writes on each wheel.
#[derive(Debug, Clone)]
pub(super) struct VoicePool {
    pub(super) voices: [Voice; VOICES],
    /// Envelope entry counters, attack and release.
    used: [usize; 2],
    held_wheel: [u8; WHEELS],
}

/// Address of word `stride * (i / 2) + (i % 2)` above `base`: the voices are paired.
fn paired(base: u32, i: usize, stride: usize) -> u32 {
    base + (stride * (i >> 1) + (i & 1)) as u32
}

impl VoicePool {
    pub(super) fn new() -> Self {
        Self {
            voices: [Voice::default(); VOICES],
            used: [0; 2],
            held_wheel: [0; WHEELS],
        }
    }

    /// The voice of a partial: `owner`'s own, else the first finished one, else the newest
    /// allocation.
    fn pick(&self, owner: Option<(u8, u8, u8)>, now: u64) -> usize {
        if owner.is_some() {
            if let Some(i) = self.voices.iter().position(|v| v.owner == owner) {
                return i;
            }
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
    fn entry(&mut self, t: &AllocTables, release: bool) -> Entry {
        let table: &[Entry] = if release { &t.release } else { &t.attack };
        let slot = &mut self.used[usize::from(release)];
        *slot = (*slot + 1) % table.len();
        table[*slot]
    }

    /// Voice words of one partial; `level` is negative on a release.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn partial(
        &mut self,
        t: &AllocTables,
        p: Partial,
        key: u8,
        level: i32,
        delay: u32,
        now: u64,
        write: &mut impl FnMut(u32, u32),
    ) {
        let owner = (p.item, key, p.entry);
        let release = level < 0;
        if release {
            if let Some(i) = self.voices.iter().position(|v| v.owner == Some(owner)) {
                let v = &mut self.voices[i];
                if v.live && !v.releasing && now < v.start {
                    v.live = false;
                    write(paired(VOICE_A, i, 10) + 8, IDLE);
                    return;
                }
            }
        }
        let i = self.pick(Some(owner), now);
        let [offset, length, mask, scale, shift] = self.entry(t, release);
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
        let (a, c) = (paired(VOICE_A, i, 10), paired(VOICE_C, i, 6));
        let scale = t.level_scale[scale.min(9) as usize] as i32;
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

    /// The voice the first key of the percussion item starts: the next attack entry with no
    /// contact delay, on the trigger bus.
    pub(super) fn trigger(&mut self, t: &AllocTables, now: u64, write: &mut impl FnMut(u32, u32)) {
        let i = self.pick(None, now);
        let [offset, length, mask, scale, shift] = self.entry(t, false);
        self.voices[i] = Voice {
            owner: Some(TRIGGER_OWNER),
            alloc: now,
            start: now,
            end: now + u64::from(length),
            releasing: false,
            live: true,
        };
        let (a, c) = (paired(VOICE_A, i, 10), paired(VOICE_C, i, 6));
        let scale = t.level_scale[scale.min(9) as usize] as i32;
        write(a + 8, IDLE);
        write(c, mask);
        write(c + 4, shift + 8);
        write(a + 4, q23_word(-((TRIGGER_LEVEL * scale) >> 8)));
        write(a + 6, RING_NOTE - 1);
        write(a + 2, ENVELOPE[0] - 1 + offset + length);
        write(VOICE_B + i as u32, (length >> 1).wrapping_neg());
        write(c + 2, (length >> 1).wrapping_sub(1));
        write(a, ONE);
        write(a + 8, TRIGGER_BUS);
    }

    /// One held write more or less on `wheel` and its new generator weight.
    pub(super) fn gen_word(
        &mut self,
        t: &AllocTables,
        wheel: usize,
        down: bool,
        write: &mut impl FnMut(u32, u32),
    ) {
        let Some(n) = self.held_wheel.get_mut(wheel) else {
            return;
        };
        *n = if down {
            (*n + 1).min(99)
        } else {
            n.saturating_sub(1)
        };
        write(GEN_BASE + wheel as u32, gen_weight(t, wheel, *n));
    }

    /// Sends every voice to the idle bus and frees it, for a stage that stops running: release
    /// tails left in DM would sound when it runs again. ASSUMED: our own reset, not an ARM
    /// routine; the word is the one the ARM writes to cancel a voice.
    pub(super) fn silence(&mut self, write: &mut impl FnMut(u32, u32)) {
        for i in 0..VOICES {
            write(paired(VOICE_A, i, 10) + 8, IDLE);
        }
        self.voices = [Voice::default(); VOICES];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q23_words_are_the_float_of_the_fixed_point_value() {
        assert_eq!(q23_word(0), 0);
        assert_eq!(f32::from_bits(q23_word(1 << 23)), 1.0);
        assert_eq!(f32::from_bits(q23_word(-(1 << 22))), -0.5);
        assert_eq!(q23_word(99_360), (99_360.0f32 / 8_388_608.0).to_bits());
        assert_eq!(q23_word(0x7F_FFFF), 0x3F7F_FFFE);
    }

    #[test]
    fn the_soft_clip_picks_its_segment_and_saturates() {
        let (shift, base) = ([1, -1], [100, 1_000]);
        assert_eq!(soft_word(3, &shift, &base, 4, 77), q23_word(106));
        assert_eq!(soft_word(16 + 6, &shift, &base, 4, 77), q23_word(1_003));
        assert_eq!(soft_word(32, &shift, &base, 4, 77), q23_word(77));
        assert_eq!(soft_word(-5, &shift, &base, 4, 77), q23_word(100));
    }

    #[test]
    fn the_trigger_takes_a_finished_voice_and_no_partial_reuses_it() {
        let t = AllocTables::synthetic();
        let mut pool = VoicePool::new();
        let mut out = Vec::new();
        pool.trigger(&t, 1_000, &mut |at, v| out.push((at, v)));
        assert_eq!(out.len(), 10);
        assert_eq!(out.last(), Some(&(VOICE_A + 8, TRIGGER_BUS)));
        assert_eq!(pool.voices[0].owner, Some(TRIGGER_OWNER));
        // still running: the next trigger takes another voice, not this one
        pool.trigger(&t, 1_001, &mut |_, _| {});
        assert_eq!(pool.voices[1].alloc, 1_001);
        pool.silence(&mut |_, _| {});
        assert!(pool.voices.iter().all(|v| v.owner.is_none()));
    }
}
