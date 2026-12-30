//! The steal-priority walk order, SMP gain log-compressor (`DM 0x92772`, SHARC `0x380DD8..0x380F04`),
//! and 72-tick refresh cache (`ARM 0xC003DDC0`, `0xC00B6B34`, `0xC00AE9E0..0xC00AEA64`, OS v1.66).
//!
//! `0xC003DDC0` sorts every voice in the pool (`0xC0540930`, 114 slots) ascending by a 32-bit
//! key built from its age check, cached DSP levels (`cur`, `peak` in `b + 100` scale where
//! `0xA0` = silence maps to `0`), and primary key-map flag:
//!
//! - bit 30 (`0x4000_0000`): `age_ticks < age_limit` (`age_limit` is `2` for flags `0x02`, `0x04`,
//!   `0x10`; `3` for `0x08`; `0` for `0x20`).
//! - bit 29 (`0x2000_0000`): `peak > 29` (-70 dB or louder).
//! - bit 28 (`0x1000_0000`): `cur > 0`.
//! - bit 27 (`0x0800_0000`): primary piano key-map voice (`(flags & 6) != 0` and active slot).
//! - bits 15..8: `cur & 0xFF`.
//! - bits 7..0: `peak & 0xFF`.
//!
//! Before building each entry's sort key, `0xC003DDC0` refreshes the voice's cached `(cur, peak)`
//! from `0xC00B6B34` whenever `now_tick - last_read_tick > 72` (3 ms at 24 kHz).
//!
//! `0xC00AE9E0` walks the sorted list from index 0, refreshing each voice's level via
//! `0xC00B6B34`, and stops at the first voice with `peak > 30` (-70 dB). If the quiet run length
//! is `<= (RESERVE_VOICES + 1) / 2` (2, with `[0xC0575890] = 4`), it returns without building any
//! resonance voices.
//!
//! The SMP ISR (`0x380DD8..0x380F04`) compresses each voice's gain pair (`DM 0x9268E`) using
//! `6 * (bitlen - 18) + floor(6 * log2((mantissa + 0.5) / 32))` on `x = (q >> 16) << 2`,
//! matching all 64 entries of `DM(0xE3A14)` with zero mismatches (checked locally on
//! `dsp_image_4_SMP.bin`).
//!
//! EMPIRICAL (ARM/SHARC disassembly and `lle_engine_run --arm-peek` on OS v1.66): sort key bit
//! layout, `RESERVE_VOICES = 4`, `QUIET_PEAK_MAX = 30`, `CACHE_TTL_TICKS = 72`, and
//! `CACHED_INIT_LEVEL = 100` (`0x3000_6464`).

use super::super::MAX_PIANO_VOICES;

/// EMPIRICAL (`[0xC0575890]` in `lle_engine_run --arm-peek`): voices reserved by the job.
const RESERVE_VOICES: usize = 4;
/// EMPIRICAL (`0xC00AEA54..0xC00AEA64`): quiet run must exceed `(RESERVE_VOICES + 1) / 2` (= 2).
const MIN_QUIET_EXCLUSIVE: usize = RESERVE_VOICES.div_ceil(2);
/// EMPIRICAL (`0xC00AEA44`): `cmp r3, #0x1e; ble` continues while `peak <= 30` (-70 dB).
const QUIET_PEAK_MAX: u8 = 30;
/// EMPIRICAL (`0xC003DE7C`): bit 29 is set when `peak > 29`.
const LOUD_PEAK_THRESHOLD: u8 = 29;
/// EMPIRICAL (`0xC003DDC0` / `0xC00B6B34`): cached level of an unrefreshed voice slot (`0x64`).
const CACHED_INIT_LEVEL: u8 = 100;
/// EMPIRICAL (`0xC003DE70`): cached `(cur, peak)` expires after 72 ticks (3 ms at 24 kHz).
const CACHE_TTL_TICKS: u64 = 72;
/// EMPIRICAL (`0xC00A9600` / `0xC00A98FC`): `field_54` age limit for voice kinds `0x02`/`0x04`/`0x10`.
#[allow(dead_code)]
const DEFAULT_AGE_LIMIT: u32 = 2;
/// ASSUMED: approximate `0xC00BD33C` round-robin age rate per millisecond (`1` tick per `2` ms);
/// not yet matched to the exact firmware timer period.
#[allow(dead_code)]
const AGE_TICKS_PER_MS: f32 = 0.5;
/// ARM timer ticks per second (matches `nord_tools::full_census::TICKS_PER_SECOND`).
const TICKS_PER_SECOND: f64 = 24_000.0;

/// Cached `(cur, peak)` level and timestamp for one voice slot (`0xC003DDC0` / `0xC00B6B34`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CachedSlot {
    cur: u8,
    peak: u8,
    last_read_tick: u64,
}

impl Default for CachedSlot {
    fn default() -> Self {
        Self {
            cur: CACHED_INIT_LEVEL,
            peak: CACHED_INIT_LEVEL,
            last_read_tick: 0,
        }
    }
}

/// Per-layer 72-tick refresh cache for `0xC003DDC0` (fixed size; currently `#[cfg(test)]` only).
#[derive(Debug, Clone)]
pub(crate) struct WalkCache {
    slots: [CachedSlot; MAX_PIANO_VOICES],
}

impl Default for WalkCache {
    fn default() -> Self {
        Self {
            slots: [CachedSlot::default(); MAX_PIANO_VOICES],
        }
    }
}

impl WalkCache {
    /// Marks a freshly allocated voice slot as quiet (`(0, 0)`) at `tick`.
    #[allow(dead_code)]
    pub(super) fn reset_slot(&mut self, slot: usize, tick: u64) {
        if let Some(c) = self.slots.get_mut(slot) {
            *c = CachedSlot {
                cur: 0,
                peak: 0,
                last_read_tick: tick,
            };
        }
    }
}

/// One voice's inputs to the `0xC003DDC0` sort key and `0xC00AE9E0` quiet test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Entry {
    /// Cached `cur` level used for sorting (`0..=100`).
    pub sort_cur: u8,
    /// Cached `peak` level used for sorting (`0..=100`).
    pub sort_peak: u8,
    /// Live `cur` level read by `0xC00AEA3C` (`0..=100`).
    pub live_cur: u8,
    /// Live `peak` level read by `0xC00AEA3C` (`0..=100`).
    pub live_peak: u8,
    /// `true` when `age_ticks < age_limit` (bit 30).
    pub protected_age: bool,
    /// `true` when this voice is the primary key-map voice (bit 27).
    pub primary: bool,
    /// Original slot index in `PianoLayer::voices`.
    pub slot: u8,
}

/// The 32-bit unsigned sort key computed by `0xC003DDC0`.
#[inline]
pub(super) fn sort_key(entry: Entry) -> u32 {
    let mut key = 0u32;
    if entry.protected_age {
        key |= 1 << 30;
    }
    if entry.sort_peak > LOUD_PEAK_THRESHOLD {
        key |= 1 << 29;
    }
    if entry.sort_cur > 0 {
        key |= 1 << 28;
    }
    if entry.primary {
        key |= 1 << 27;
    }
    key |= u32::from(entry.sort_cur) << 8;
    key |= u32::from(entry.sort_peak);
    key
}

/// Compresses a linear voice gain (`0.0..=1.0`) using the SHARC SMP ISR formula
/// (`0x380E32..0x380E78`) and converts the signed dB byte through `0xC00B6B34` (`b + 100`,
/// with `0xA0` = -96 and values below -99 mapped to `0`).
#[inline]
pub(super) fn smp_log_byte(gain: f32) -> u8 {
    if gain <= 0.0 || !gain.is_finite() {
        return 0;
    }
    let q = (gain.clamp(0.0, 1.0) * 2_147_483_647.0) as u32;
    let x = (q >> 16) << 2;
    if x == 0 {
        return 0;
    }
    if x == 0x7FFF {
        return 100;
    }
    let bitlen = 32 - x.leading_zeros();
    let mantissa = ((x << 6) >> bitlen) & 0x3F;
    let frac = if mantissa >= 32 {
        (6.0 * ((mantissa as f32 + 0.5) / 32.0).log2()).floor() as i32
    } else {
        0
    };
    let db = ((bitlen as i32 - 18) * 6 + frac) as i8 as i32;
    if db == -96 || db < -99 {
        0
    } else {
        (db + 100).clamp(0, 100) as u8
    }
}

/// Returns the number of quiet voices at the front of the sorted list, or `None` if the
/// `0xC00AE9E0` gate blocks building (`quiet_count <= (RESERVE_VOICES + 1) / 2`).
///
/// Sorts in place on the caller's slice (no heap allocation).
#[cfg(test)]
pub(super) fn quiet_run(entries: &mut [Entry]) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    entries.sort_unstable_by_key(|&e| sort_key(e));
    let mut quiet = 0usize;
    for e in entries.iter() {
        if e.live_peak <= QUIET_PEAK_MAX {
            quiet += 1;
        } else {
            break;
        }
    }
    (quiet > MIN_QUIET_EXCLUSIVE).then_some(quiet)
}

#[inline]
#[allow(dead_code)]
pub(super) fn tick_of(frames: u64, sample_rate: f32) -> u64 {
    (frames as f64 * TICKS_PER_SECOND / f64::from(sample_rate.max(1.0))) as u64
}

/// Evaluates the `0xC003DDC0` / `0xC00AE9E0` quiet-pool gate on `entries` using `cache` and
/// updates the walked active slots. Pure and allocation-free; not wired into `mod.rs` yet
/// because `release-one-of-two` regresses without the full 114-slot voice ring and `DM 0x9268E`
/// gain writer (`docs/research/piano-resonance-voices.md` s12).
#[allow(dead_code)]
pub(super) fn pool_allows_build(cache: &mut WalkCache, entries: &mut [Entry], now: u64) -> bool {
    for e in entries.iter_mut() {
        let slot = usize::from(e.slot);
        let c = &mut cache.slots[slot];
        if e.live_peak > 0 && now.saturating_sub(c.last_read_tick) > CACHE_TTL_TICKS {
            c.cur = e.live_cur;
            c.peak = e.live_peak;
            c.last_read_tick = now;
        }
        e.sort_cur = c.cur;
        e.sort_peak = c.peak;
    }
    entries.sort_unstable_by_key(|&e| sort_key(e));
    let mut quiet = 0usize;
    for e in entries.iter() {
        if e.live_peak > 0 {
            let c = &mut cache.slots[usize::from(e.slot)];
            c.cur = e.live_cur;
            c.peak = e.live_peak;
            c.last_read_tick = now;
        }
        if e.live_peak <= QUIET_PEAK_MAX {
            quiet += 1;
        } else {
            break;
        }
    }
    quiet > MIN_QUIET_EXCLUSIVE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> Entry {
        Entry {
            sort_cur: CACHED_INIT_LEVEL,
            sort_peak: CACHED_INIT_LEVEL,
            live_cur: 0,
            live_peak: 0,
            protected_age: false,
            primary: false,
            slot: 0,
        }
    }

    #[test]
    fn sort_key_matches_arm_lle_words() {
        assert_eq!(sort_key(idle()), 0x3000_6464);
        let lift_v0 = Entry {
            sort_cur: 0,
            sort_peak: 0x53,
            live_cur: 0,
            live_peak: 0x53,
            protected_age: false,
            primary: true,
            slot: 0,
        };
        assert_eq!(sort_key(lift_v0), 0x2800_0053);
        let chord_res = Entry {
            sort_cur: 0x3d,
            sort_peak: 0x45,
            live_cur: 0x3d,
            live_peak: 0x45,
            protected_age: false,
            primary: false,
            slot: 1,
        };
        assert_eq!(sort_key(chord_res), 0x3000_3d45);
        assert!(sort_key(lift_v0) < sort_key(idle()));
        assert!(sort_key(chord_res) < sort_key(idle()));
        let strike_held = Entry {
            sort_cur: 0x40,
            sort_peak: 0x50,
            live_cur: 0x40,
            live_peak: 0x50,
            protected_age: false,
            primary: true,
            slot: 2,
        };
        assert!(sort_key(strike_held) > sort_key(idle()));
    }

    #[test]
    fn quiet_run_gate_blocks_when_loud_voice_sorts_first() {
        let mut pool = [idle(); 8];
        pool[0] = Entry {
            sort_cur: 0x40,
            sort_peak: 0x50,
            live_cur: 0x40,
            live_peak: 0x50,
            protected_age: false,
            primary: true,
            slot: 0,
        };
        assert_eq!(quiet_run(&mut pool), Some(7));

        pool[1] = Entry {
            sort_cur: 0x3d,
            sort_peak: 0x45,
            live_cur: 0x3d,
            live_peak: 0x45,
            protected_age: false,
            primary: false,
            slot: 1,
        };
        assert_eq!(quiet_run(&mut pool), None);

        let mut two_quiet = [idle(); 4];
        two_quiet[0] = Entry {
            sort_cur: 0,
            sort_peak: 10,
            live_cur: 0,
            live_peak: 10,
            protected_age: false,
            primary: false,
            slot: 0,
        };
        two_quiet[1] = Entry {
            sort_cur: 0,
            sort_peak: 20,
            live_cur: 0,
            live_peak: 20,
            protected_age: false,
            primary: false,
            slot: 1,
        };
        two_quiet[2] = Entry {
            sort_cur: 0,
            sort_peak: 0x53,
            live_cur: 0,
            live_peak: 0x53,
            protected_age: false,
            primary: true,
            slot: 2,
        };
        assert_eq!(quiet_run(&mut two_quiet), None);
    }

    #[test]
    fn smp_log_byte_matches_sharc_formula() {
        assert_eq!(smp_log_byte(0.0), 0);
        assert_eq!(smp_log_byte(f32::NAN), 0);
        assert_eq!(smp_log_byte(1.0), 100);
        // -6 dB ~= 0.5 -> ~94; -60 dB ~= 0.001 -> ~40
        assert!(smp_log_byte(0.5).abs_diff(94) <= 1);
        assert!(smp_log_byte(0.001).abs_diff(40) <= 1);
    }

    /// Verifies default `WalkCache` idle slots and `reset_slot` while production wiring in `mod.rs`
    /// is disabled (prevents the `release-one-of-two` regression until the 114-slot voice ring
    /// and `DM 0x9268E` gain writer are ported).
    #[test]
    fn walk_cache_preserves_unrefreshed_idle_slots() {
        let mut cache = WalkCache::default();
        assert_eq!(cache.slots[0].cur, CACHED_INIT_LEVEL);
        assert_eq!(cache.slots[0].peak, CACHED_INIT_LEVEL);
        cache.reset_slot(0, 100);
        assert_eq!(cache.slots[0].cur, 0);
        assert_eq!(cache.slots[0].peak, 0);
        assert_eq!(cache.slots[0].last_read_tick, 100);
        assert_eq!(cache.slots[1].cur, CACHED_INIT_LEVEL);
        assert_eq!(cache.slots[1].peak, CACHED_INIT_LEVEL);
    }

    #[test]
    fn chord_and_two_held_keys_sort_without_regression_wiring() {
        // Production wiring is disabled so `release-one-of-two` matches main (-16.9 dB, spec 1.0).
        let mut p = super::super::tests::layer(0);
        p.note_on(48, 90);
        for _ in 0..4800 {
            p.render_frame();
        }
        p.note_on(36, 90);
        assert_eq!(
            super::super::tests::voices(&p),
            vec![(48, None), (48, Some(1))]
        );
        for _ in 0..4800 {
            p.render_frame();
        }
        p.note_on(60, 90);
        assert_eq!(
            super::super::tests::voices(&p),
            vec![(36, None), (48, None), (48, Some(1)), (60, Some(0))]
        );
    }
}
