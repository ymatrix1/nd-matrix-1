//! The firmware's cross-fade on a delay time change in Digital mode
//! (`FirmwareFx::delay_time_fade`, `docs/research/fx-delay-fade.md`, `fx-delay-pru.md`).
//!
//! Every delay unit reads two taps, the old time and the new one, and a weight `x` that rises from
//! 0 to 32768: `out = new x / 32768 + old (1 - x / 32768)`. On the organ units the DSP routine
//! `0x1208D9` adds 30 to `x` once a call; on the piano and synth units the PRU0 program adds 15
//! once a DSP frame and hands `x` to the DSP. Both take 50 ms. The engine without the switch jumps
//! to the new tap at once.
//!
//! The ARM writes a new time at most every 250 ms. A change that comes sooner is not written: it
//! arms a 250 ms retry **from the change**, and while that retry is pending later changes are not
//! looked at. When it expires the ARM writes the time of that moment. So a change 200 ms after a
//! write lands about 450 ms after it (`tools/pru_delay.py record`, `fx-delay-pru.md` s5). The fade
//! lasts 50 ms, so no change reaches a fade in flight.
//!
//! VERIFIED: the spacing (ARM run, organ, synth and piano units). EMPIRICAL (the same recorded
//! run, no test reads it against firmware): the retry. ASSUMED: a Master
//! Clock tap is limited the same way.

use super::fw_delay_analog::DelayUnit;

/// VERIFIED: the weight step of one organ call, `trunc(30.199293)`; saturates on call 1093
/// (`sharc-fx` run of `0x1208D9`, `fx-delay-fade.md` s3).
///
/// Check: `the_steps_and_spacing_are_the_captured_ones`.
const ORGAN_STEP: u64 = 30;
/// VERIFIED: the step the ARM writes into the PRU record of a piano or synth unit
/// (`tools/pru_delay.py record`), added once a DSP frame; the PRU program saturates on frame 2185
/// (`tools/pru_delay.py check`, `fx-delay-pru.md` s2, s3).
const PRU_STEP: u64 = 15;
/// VERIFIED: the ARM's shortest time between two time writes, and the delay of its retry: 6,000
/// ticks of its 24 kHz timer.
///
/// Check: `the_steps_and_spacing_are_the_captured_ones`.
const WRITE_SPACING_S: f64 = 6_000.0 / 24_000.0;
/// VERIFIED: full scale of the weight.
///
/// Check: `the_steps_and_spacing_are_the_captured_ones`.
const FULL: u64 = 32_768;
/// VERIFIED: a DSP unit makes one call a pass of two frames (`fx-unit-rates.md`).
///
/// Check: `a_call_covers_the_frames_of_the_boot_block_count`.
const CALLS_PER_SECOND: f64 = crate::organ::FIRMWARE_FRAME_RATE_HZ / 2.0;

/// `(weight step, steps a second)` of a unit.
const fn ramp(unit: DelayUnit) -> (u64, f64) {
    match unit {
        DelayUnit::Organ => (ORGAN_STEP, CALLS_PER_SECOND),
        DelayUnit::Piano | DelayUnit::Synth => (PRU_STEP, crate::organ::FIRMWARE_FRAME_RATE_HZ),
    }
}

/// The two taps of one chain and the progress of the fade between them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct FwDelayFade {
    new: f32,
    old: f32,
    /// Steps of the unit since the fade began, fractional at the host rate.
    steps: f64,
    /// Seconds since the last time write, saturating once another is allowed.
    since: f64,
    /// Seconds left of the retry a too early change armed.
    retry: Option<f64>,
    primed: bool,
}

/// What to read this frame: `new` weighted by `weight`, `old` by the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Taps {
    pub new: f32,
    pub old: f32,
    pub weight: f32,
}

impl FwDelayFade {
    /// Forgets the taps: the next frame starts on its target with no fade (program load, delay off).
    pub(super) fn park(&mut self) {
        self.primed = false;
    }

    fn weight(&self, unit: DelayUnit) -> f32 {
        let x = (self.steps.floor() as u64)
            .saturating_mul(ramp(unit).0)
            .min(FULL);
        x as f32 / FULL as f32
    }

    /// One frame of the ARM's caller: whether it writes `target` now.
    fn write_now(&mut self, target: f32, dt: f64) -> bool {
        // half a frame of slack: the sum of the host frames is not exact
        let slack = dt / 2.0;
        match self.retry.as_mut() {
            Some(left) => {
                *left -= dt;
                if *left > slack {
                    return false;
                }
                self.retry = None;
                target != self.new
            }
            None if target == self.new => false,
            None if self.since + slack >= WRITE_SPACING_S => true,
            None => {
                self.retry = Some(WRITE_SPACING_S);
                false
            }
        }
    }

    /// Advances one host frame towards `target` (in samples of the delay line).
    pub(super) fn advance(&mut self, target: f32, sample_rate: f32, unit: DelayUnit) -> Taps {
        if !self.primed {
            *self = Self {
                new: target,
                old: target,
                steps: FULL as f64,
                since: WRITE_SPACING_S,
                retry: None,
                primed: true,
            };
        } else {
            let dt = 1.0 / f64::from(sample_rate.max(1.0));
            self.since = (self.since + dt).min(WRITE_SPACING_S);
            if self.write_now(target, dt) {
                self.old = self.new;
                self.new = target;
                self.steps = 0.0;
                self.since = 0.0;
            } else {
                self.steps += ramp(unit).1 * dt;
            }
        }
        Taps {
            new: self.new,
            old: self.old,
            weight: self.weight(unit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::LayerFxChain;

    const FS: f32 = 48_000.0;

    const UNITS: [DelayUnit; 3] = [DelayUnit::Organ, DelayUnit::Piano, DelayUnit::Synth];

    #[test]
    fn a_new_time_starts_on_the_old_tap_and_reaches_the_new_one_in_50_ms_on_every_unit() {
        for unit in UNITS {
            let mut f = FwDelayFade::default();
            assert_eq!(
                f.advance(100.0, FS, unit).weight,
                1.0,
                "first frame: no fade"
            );
            let t = f.advance(200.0, FS, unit);
            assert_eq!((t.new, t.old, t.weight), (200.0, 100.0, 0.0));
            let weights: Vec<f32> = (0..2500)
                .map(|_| f.advance(200.0, FS, unit).weight)
                .collect();
            assert!(weights.windows(2).all(|w| w[1] >= w[0]));
            let full_at = weights.iter().position(|&w| w >= 1.0).expect("fade ends");
            let ms = (full_at + 1) as f32 * 1000.0 / FS;
            assert!((ms - 50.36).abs() < 0.1, "{unit:?}: {ms} ms");
        }
    }

    /// Frames from the write of time 200 until time 300 is written, when it is asked for `after`
    /// frames after that write.
    fn landing(after: usize) -> usize {
        let unit = DelayUnit::Piano;
        let mut f = FwDelayFade::default();
        f.advance(100.0, FS, unit);
        assert_eq!(f.advance(200.0, FS, unit).new, 200.0, "written at once");
        for _ in 1..after {
            f.advance(200.0, FS, unit);
        }
        (after..40_000)
            .find(|_| f.advance(300.0, FS, unit).new == 300.0)
            .expect("written")
    }

    #[test]
    fn an_early_change_lands_250_ms_after_it_not_after_the_last_write() {
        // 200 ms after a write: about 450 ms
        let at = landing(9_600);
        assert!((at as i64 - 21_600).abs() <= 2, "{at}");
        let at = landing(1);
        assert!((at as i64 - 12_001).abs() <= 2, "{at}");
        // either side of the spacing, with no retry armed
        assert!((landing(11_998) as i64 - 23_998).abs() <= 2);
        assert_eq!(landing(12_000), 12_000);
    }

    #[test]
    fn a_pending_retry_takes_the_time_of_the_moment_and_park_forgets() {
        let unit = DelayUnit::Piano;
        let mut f = FwDelayFade::default();
        f.advance(100.0, FS, unit);
        f.advance(200.0, FS, unit);
        f.advance(300.0, FS, unit);
        let written = (0..24_000)
            .map(|_| f.advance(400.0, FS, unit))
            .find(|t| t.new != 200.0)
            .expect("written");
        assert_eq!(
            (written.new, written.old, written.weight),
            (400.0, 200.0, 0.0)
        );
        f.advance(500.0, FS, unit);
        f.park();
        let t = f.advance(600.0, FS, unit);
        assert_eq!((t.new, t.weight), (600.0, 1.0));
        assert_eq!(f.retry, None);
    }

    /// Output of an organ chain whose time jumps while a ramp of clicks-free sine runs.
    fn run(fade: bool, unit: DelayUnit, analog: bool) -> Vec<f32> {
        let mut c = LayerFxChain::new(FS);
        c.delay_unit = unit;
        c.firmware_fx.delay_time_fade = fade;
        c.delay_enabled = true;
        c.delay_analog = analog;
        c.delay_time_ms = 100.0;
        c.delay_mix = 1.0;
        c.delay_feedback = 0.0;
        (0..24_000)
            .map(|n| {
                if n == 12_000 {
                    c.delay_time_ms = 137.3;
                }
                let x = 0.3 * (n as f32 * 0.02).sin();
                c.process_delay(x, x, 120.0, 1.0 / FS)[0]
            })
            .collect()
    }

    fn largest_step(x: &[f32]) -> f32 {
        x.windows(2).fold(0.0, |m, w| m.max((w[1] - w[0]).abs()))
    }

    #[test]
    fn the_switch_removes_the_jump_of_a_digital_delay_on_every_unit() {
        for unit in UNITS {
            let (off, on) = (run(false, unit, false), run(true, unit, false));
            assert_eq!(off[..12_000], on[..12_000], "same until the time moves");
            let (j_off, j_on) = (largest_step(&off[11_990..]), largest_step(&on[11_990..]));
            assert!(j_on < 0.5 * j_off, "{unit:?}: jump {j_on} against {j_off}");
            // after the fade both read the new tap
            assert_eq!(off[20_000..], on[20_000..]);
            assert_eq!(run(true, unit, true), run(false, unit, true), "analog");
        }
    }

    #[test]
    fn the_steps_and_spacing_are_the_captured_ones() {
        use super::super::fw_params::fx_verified_words::int;
        assert_eq!(ORGAN_STEP, int("fade_organ_step"));
        assert_eq!(PRU_STEP, int("fade_pru_step"));
        assert_eq!(FULL, int("fade_full"));
        let ticks = int("fade_spacing_ticks") as f64;
        assert_eq!(WRITE_SPACING_S, ticks / 24_000.0);
    }

    #[test]
    fn a_call_covers_the_frames_of_the_boot_block_count() {
        let n = super::super::fw_params::fx_verified_words::int("blocks_piano") as f64;
        let calls = crate::organ::FIRMWARE_FRAME_RATE_HZ / (2.0 * n);
        assert_eq!(CALLS_PER_SECOND, calls);
    }
}
