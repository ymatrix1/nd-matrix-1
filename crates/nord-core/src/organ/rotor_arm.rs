//! The ARM's Leslie rotor speeds and ramps, shared by the engine rotary and the firmware processor.
//!
//! Source: the rotor state block of the organ part (`0x9115D2B0` in the settled harness) and its
//! update `0xC02090F4`, [`docs/research/fx-leslie.md`](../../../../docs/research/fx-leslie.md) s11.
//!
//! * VERIFIED (state block, `tools/arm_leslie_speeds.py`): horn slow 0.80 Hz, fast 7.0 Hz, rotor
//!   slow 0.73 Hz, fast 6.4 Hz, in the ARM's own unit (it assumes a 44.1 kHz DSP frame rate).
//! * VERIFIED (run: the `lle_engine_run --dump-msgs` speed words after a CC 108 switch hold 105
//!   horn and 568 rotor values from slow to fast, 227.9 DSP passes apart): the speed moves linearly,
//!   per update `+0.06` (horn) / `+0.01` (rotor) Hz up and `-0.06` / `-0.0218` Hz down, so slow to
//!   fast takes 104 updates for the horn and 567 for the rotor.
//! * VERIFIED (code, `0xC01185C0..0xC0118650`): the update is a periodic timer entry with the
//!   period word `0xF0` = 240 ticks of a counter that runs at 24,000 per second (the arp clock law
//!   of `synth-arp-patterns.md` s8.2; `tests::the_follower_and_period_are_the_constructor_literals`,
//!   `tests::the_tick_rate_is_the_one_the_firmware_sets_up`).
//! * VERIFIED (code `0x8000030C`, LLE run, `docs/research/leslie-rotor-period.md`): the list
//!   walker looks at one entry every 4 ticks and re-arms it `due = now + 240`. With the 21 entries
//!   of the booted list an entry is seen every 84 ticks, so the update runs every 252 ticks =
//!   **10.5 ms** and the ramps are 5.9 and 0.94 Hz/s up (horn 1.09 s, rotor 5.95 s slow to fast).
//! * The DSP words are `int(hz * 8388607 / 11025) << 8` at a call rate of `fs / 2`, so the speed
//!   the rotors really turn at is the ARM's value times `F / 44,100` (`F` = 43,402.34 Hz).

use super::lane_mix::FIRMWARE_FRAME_RATE_HZ;

/// ARM timer ticks per second.
///
/// VERIFIED: the rate the firmware asks of its timer
/// (`tests::the_tick_rate_is_the_one_the_firmware_sets_up`; `arm_tick_probe.py wheel` reads
/// `PRD34 = 1000`, `24_000.0 Hz`, rotor timer entry `id=19` at `0xC02090F4` with period 240;
/// `tools/verify_lle_organ_piano_wave15.py` confirms the 24 MHz literal `0x016E3600` at
/// `0xC0050328`, `0xC00698A8`, `0xC029EB1C`). ASSUMED: the physical PCB 24 MHz input clock crystal.
pub const TICK_HZ: f64 = 24_000.0;
/// The period word of the rotor's timer entry (VERIFIED, constructor `0xC01185C0..0xC0118650`).
/// Check: `tools/arm_tick_probe.py` (24,000 Hz, period 240, walked every 4th tick).
pub const PERIOD_TICKS: u32 = 240;
/// Ticks between two looks of the list walker (VERIFIED, run: `tools/arm_tick_probe.py wheel`,
/// 128 of 512 slots, every 4th; `lle_engine_run` speed words then come every 252 ticks).
pub const WALK_TICKS: u32 = 4;
/// Entries of the walked list in the booted firmware.
///
/// EMPIRICAL (LLE memory peeks, no committed check): `lle_engine_run --arm-peek '0xC0583110>0:232'`
/// reads 21 with the factory program `B3 Chords n Solo` and 20 with `Farfisa II`, so the count
/// depends on what the program starts (`docs/research/leslie-rotor-period.md`); the Python harness
/// lists 17.
pub const LIST_ENTRIES: u32 = 21;
/// Ticks between two rotor updates: the first look at the entry at or after its due time.
pub const UPDATE_TICKS: u32 =
    PERIOD_TICKS.div_ceil(WALK_TICKS * LIST_ENTRIES) * (WALK_TICKS * LIST_ENTRIES);
/// Seconds between two rotor updates.
pub const UPDATE_S: f32 = (UPDATE_TICKS as f64 / TICK_HZ) as f32;
/// The nominal period the port used before D1616 (`--legacy-leslie-rotor-period`): the period
/// word alone, without the list walk.
pub const LEGACY_UPDATE_S: f32 = (PERIOD_TICKS as f64 / TICK_HZ) as f32;
/// The frame rate the ARM assumes when it converts Hz into the DSP phase words.
pub const ARM_NOMINAL_FS: f64 = 44_100.0;

/// One rotor section of the ARM state block (speeds in Hz at the ARM's nominal frame rate).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Slow speed (Chorale).
    pub slow: f64,
    /// Fast speed (Tremolo).
    pub fast: f64,
    /// Speed change per update while accelerating.
    pub up: f64,
    /// Speed change per update while braking (magnitude).
    pub down: f64,
}

/// The treble horn section (state block `+0x08..+0x50`).
pub const HORN: Section = Section {
    slow: 0.80,
    fast: 7.0,
    up: 0.06,
    down: 0.06,
};
/// The bass rotor section (state block `+0x70..+0xB8`).
pub const ROTOR: Section = Section {
    slow: 0.73,
    fast: 6.4,
    up: 0.01,
    down: 0.0218,
};

/// Half of the horn follower factor, the double the ARM keeps at state block `+0x58`.
///
/// VERIFIED: stored once by the block's constructor (`0xC0118428`); with it [`speed_words`] gives
/// the follower words the ARM writes at 0.80, 0.86 and 7.0 Hz
/// (`docs/research/leslie-program-recall.md`).
/// Checks: `the_speed_words_are_the_words_the_arm_writes`, `tools/arm_leslie_speeds.py`.
const FOLLOW_HALF: f64 = 0.287_621_2;

/// The three DSP speed words `[0xB2F25 rotor, 0xB2F26 horn, 0xB2FA1 horn follower]` for speeds in
/// the ARM's nominal Hz. Allocation free.
///
/// VERIFIED (`0xC020D68C`): `int(f32(hz) * 8388607 / 11025) << 8`; the follower is computed from
/// the horn's integer word, `int(2 * (word * FOLLOW_HALF)) << 8`, not from the horn's Hz.
/// Checks: `the_speed_words_are_the_words_the_arm_writes`, `tools/arm_leslie_speeds.py`.
pub fn speed_words(rotor_hz: f64, horn_hz: f64) -> [u32; 3] {
    let int = |hz: f64| (hz as f32 * 8_388_607.0_f32 / 11_025.0_f32) as u32;
    let horn = int(horn_hz);
    let follower = (2.0 * (f64::from(horn) * FOLLOW_HALF)) as u32;
    [int(rotor_hz) << 8, horn << 8, follower << 8]
}

/// Ratio between the physical rotor speed and the ARM's nominal Hz (`F / 44,100`).
pub fn physical_ratio() -> f32 {
    (FIRMWARE_FRAME_RATE_HZ / ARM_NOMINAL_FS) as f32
}

impl Section {
    /// Slow speed in physical Hz (the DSP words at the real frame rate).
    pub fn slow_hz(self) -> f32 {
        self.slow as f32 * physical_ratio()
    }

    /// Fast speed in physical Hz.
    pub fn fast_hz(self) -> f32 {
        self.fast as f32 * physical_ratio()
    }

    /// One update of the ARM ramp in physical Hz: `now` moves by the up or down step toward
    /// `target` and never passes it (`step_scale` stretches the steps, 1.0 = the ARM's).
    pub fn step(self, now: f32, target: f32, step_scale: f32) -> f32 {
        let r = physical_ratio() * step_scale;
        if now < target {
            (now + self.up as f32 * r).min(target)
        } else {
            (now - self.down as f32 * r).max(target)
        }
    }
}

/// Fixed update clock: counts the ARM updates of `period` seconds that fall into `dt` seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct UpdateClock {
    acc: f32,
}

impl UpdateClock {
    /// Adds `dt` seconds; returns the number of updates due (0 or more).
    #[inline]
    pub fn advance(&mut self, dt: f32, period: f32) -> u32 {
        self.acc += dt;
        let mut n = 0;
        while self.acc >= period {
            self.acc -= period;
            n += 1;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn updates_to(sec: Section, from: f32, to: f32) -> u32 {
        let (mut now, mut n) = (from, 0);
        while (now - to).abs() > 1e-6 && n < 100_000 {
            now = sec.step(now, to, 1.0);
            n += 1;
        }
        n
    }

    #[test]
    fn the_update_is_10_5_ms_from_252_ticks_at_24_khz() {
        assert!((UPDATE_S - 0.0105).abs() < 1e-9);
        assert!((TICK_HZ * f64::from(UPDATE_S) - 252.0).abs() < 1e-3);
    }

    #[test]
    fn horn_takes_104_updates_and_rotor_567_from_slow_to_fast() {
        // The harness run of `0xC02090F4` (700 calls) reached the fast value at call index 103
        // (horn) and 566 (rotor), i.e. after 104 and 567 updates.
        let (hs, hf) = (HORN.slow_hz(), HORN.fast_hz());
        let (rs, rf) = (ROTOR.slow_hz(), ROTOR.fast_hz());
        assert_eq!(updates_to(HORN, hs, hf), 104);
        assert_eq!(updates_to(ROTOR, rs, rf), 567);
        let secs = |n: u32| n as f32 * UPDATE_S;
        assert_eq!(UPDATE_TICKS, 252);
        assert!((secs(104) - 1.092).abs() < 1e-6 && (secs(567) - 5.9535).abs() < 1e-5);
    }

    #[test]
    fn braking_follows_the_down_steps() {
        // fast to slow in the harness: horn 0.06 per update, rotor 0.0218 per update
        assert_eq!(updates_to(HORN, HORN.fast_hz(), HORN.slow_hz()), 104);
        assert_eq!(updates_to(ROTOR, ROTOR.fast_hz(), ROTOR.slow_hz()), 261);
        // stop: the horn reaches 0 from slow within 14 updates, the rotor from slow in 34
        assert_eq!(updates_to(HORN, HORN.slow_hz(), 0.0), 14);
        assert_eq!(updates_to(ROTOR, ROTOR.slow_hz(), 0.0), 34);
    }

    #[test]
    fn speeds_are_physical_hz_at_the_dsp_frame_rate() {
        assert!((HORN.slow_hz() - 0.7873).abs() < 5e-4);
        assert!((HORN.fast_hz() - 6.8892).abs() < 5e-4);
        assert!((ROTOR.slow_hz() - 0.7185).abs() < 5e-4);
        assert!((ROTOR.fast_hz() - 6.2987).abs() < 5e-4);
    }

    #[test]
    fn the_speed_words_are_the_words_the_arm_writes() {
        assert_eq!(speed_words(0.73, 0.80), [0x22B00, 0x26000, 0x15D00]);
        assert_eq!(speed_words(0.74, 0.86), [0x23300, 0x28E00, 0x17800]);
        // fast: a follower of 0.5748 x the horn's Hz would give 0xBF500
        assert_eq!(speed_words(6.4, 7.0), [0x13_0500, 0x14_CE00, 0x0B_F700]);
        assert_eq!(speed_words(0.0, 0.0), [0; 3]);
    }

    #[test]
    fn the_clock_counts_whole_updates() {
        let mut c = UpdateClock::default();
        let n: u32 = (0..48_000)
            .map(|_| c.advance(1.0 / 48_000.0, UPDATE_S))
            .sum();
        assert!((95..=96).contains(&n), "{n}");
        let mut c = UpdateClock::default();
        let old = |_| c.advance(1.0 / 48_000.0, LEGACY_UPDATE_S);
        let n: u32 = (0..48_000).map(old).sum();
        assert!((99..=100).contains(&n), "{n}");
    }

    /// The constructor of the rotor state block (`0xC01185C0..0xC0118650`): its follower
    /// literal (a double) and the period it adds to the current time (`adds r2, r2, #240`).
    #[test]
    fn the_follower_and_period_are_the_constructor_literals() {
        use super::super::vox_data::{arm_code_v166, code_word};
        let Some(code) = arm_code_v166() else { return };
        let (lo, hi) = (code_word(&code, 0x11_8320), code_word(&code, 0x11_8324));
        let half = f64::from_bits(u64::from(hi) << 32 | u64::from(lo));
        assert_eq!(half.to_bits(), FOLLOW_HALF.to_bits());
        let adds = code_word(&code, 0x11_8604);
        assert_eq!(adds & 0xFFFF_F000, 0xE292_2000, "adds r2, r2, #imm");
        let period = (adds & 0xFF).rotate_right(2 * (adds >> 8 & 0xF));
        assert_eq!(period, PERIOD_TICKS);
    }

    /// The tick rate is the argument of the timer set-up call `0xC005019C` at `0xC00699C0`.
    #[test]
    fn the_tick_rate_is_the_one_the_firmware_sets_up() {
        use super::super::vox_data::{arm_code_v166, code_word};
        let Some(code) = arm_code_v166() else { return };
        let ldr = code_word(&code, 0x6_99B4);
        assert_eq!(ldr & 0xFFFF_F000, 0xE59F_2000, "ldr r2, [pc, #imm]");
        let at = 0x6_99B4 + 8 + (ldr & 0xFFF) as usize;
        assert_eq!(f64::from(code_word(&code, at)), TICK_HZ);
        let call = code_word(&code, 0x6_99C0);
        let target = 0x6_99C0 + 8 + i64::from(((call << 8) as i32) >> 6);
        assert_eq!((call >> 24, target), (0xEB, 0x5_019C));
    }
}
