//! The firmware's cross-fade on a delay time change in Digital mode
//! (`FirmwareFx::delay_time_fade`, `docs/research/fx-delay-fade.md`, `fx-delay-pru.md`).
//!
//! Every delay unit reads two taps, the old time and the new one, and a weight `x` that rises from
//! 0 to 32768: `out = new x / 32768 + old (1 - x / 32768)`. On the organ units the DSP routine
//! `0x1208D9` adds 30 to `x` once a call; on the piano and synth units the PRU0 program adds 15
//! once a DSP frame and hands `x` to the DSP. Both take 50 ms. The engine without the switch jumps
//! to the new tap at once.
//!
//! ASSUMED: when the time moves again during a fade, the new time waits for the fade to end (the
//! ARM rate limits its writes; the period is not measured).

use super::fw_delay_analog::DelayUnit;

/// VERIFIED: the weight step of one organ call, `trunc(30.199293)`; saturates on call 1093
/// (`sharc-fx` run of `0x1208D9`, `fx-delay-fade.md` s3).
const ORGAN_STEP: u64 = 30;
/// VERIFIED: the step the ARM writes into the PRU record of a piano or synth unit
/// (`tools/pru_delay.py record`), added once a DSP frame; the PRU program saturates on frame 2185
/// (`tools/pru_delay.py check`, `fx-delay-pru.md` s2, s3).
const PRU_STEP: u64 = 15;
/// VERIFIED: full scale of the weight.
const FULL: u64 = 32_768;
/// VERIFIED: a DSP unit makes one call a pass of two frames (`fx-unit-rates.md`).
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

    /// Advances one host frame towards `target` (in samples of the delay line).
    pub(super) fn advance(&mut self, target: f32, sample_rate: f32, unit: DelayUnit) -> Taps {
        if !self.primed {
            *self = Self {
                new: target,
                old: target,
                steps: FULL as f64,
                primed: true,
            };
        } else if target != self.new && self.weight(unit) >= 1.0 {
            self.old = self.new;
            self.new = target;
            self.steps = 0.0;
        } else {
            self.steps += ramp(unit).1 / f64::from(sample_rate.max(1.0));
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

    #[test]
    fn a_change_during_a_fade_waits_and_park_forgets() {
        let unit = DelayUnit::Piano;
        let mut f = FwDelayFade::default();
        f.advance(100.0, FS, unit);
        f.advance(200.0, FS, unit);
        let t = f.advance(300.0, FS, unit);
        assert_eq!((t.new, t.old), (200.0, 100.0));
        f.park();
        let t = f.advance(300.0, FS, unit);
        assert_eq!((t.new, t.weight), (300.0, 1.0));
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
}
