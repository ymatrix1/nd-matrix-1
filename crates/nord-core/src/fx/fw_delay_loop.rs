//! The extra frames of the firmware delay's feedback loop: `FirmwareFx::delay_loop_latency`
//! (piano unit, default since D1467) and `delay_loop_latency_units` (synth, organ; default after
//! full-LLE verification, `--legacy-delay-loop-latency-units` opts out).
//!
//! VERIFIED (port [`super::FwDelay`] of `0x1206B0`, held to the `sharc-fx` oracle): the routine
//! makes its sends from the taps of the **previous** call (`c[0x1D..0x20]`), and filters and writes
//! them one call later again. So with the first echo `D` frames after the input, the repeats follow
//! every `D + 2` frames, not every `D` (`tests_delay_routine_null`).
//!
//! VERIFIED (`sharc-fx` probe, `tools/fx_delay_loop_lag.py`): the organ routine `0x1208D9` sends
//! the previous call's taps (one block, two frames), and the synth routine `0x1208AF` (two blocks a
//! call) sends the previous block's taps (two synth unit frames).

use super::fw_delay_analog::DelayUnit;

/// Frames of the unit's rate the loop is longer than the first echo: one block. VERIFIED (above).
///
/// Check: `the_extra_length_is_the_captured_number_of_blocks`.
const LOOP_FRAMES: f64 = 2.0;
/// History kept, in host frames: enough for two piano unit frames at 384 kHz (17.7).
const LEN: usize = 24;

/// The last taps of one layer's delay, for the feedback path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FwDelayLoop {
    taps: [[f32; 2]; LEN],
    at: usize,
}

impl Default for FwDelayLoop {
    fn default() -> Self {
        Self {
            taps: [[0.0; 2]; LEN],
            at: 0,
        }
    }
}

impl FwDelayLoop {
    /// Stores `tap` and returns the one to feed back: the tap of two unit frames ago on a unit
    /// switched on (`on` = piano, synth and organ), elsewhere `tap` itself.
    ///
    /// Between host frames a 4 point Lagrange read is used. At 48 kHz (2.21 piano frames) it costs
    /// 0.3 dB a repeat at 10 kHz and 1.3 dB at 15 kHz (test `the_loss_of_the_read_stays_small`);
    /// at the unit rate it is exact.
    pub(super) fn process(
        &mut self,
        tap: [f32; 2],
        sample_rate: f32,
        unit: DelayUnit,
        on: (bool, bool),
    ) -> [f32; 2] {
        let wanted = if unit == DelayUnit::Piano { on.0 } else { on.1 };
        if !wanted {
            return tap;
        }
        self.at = (self.at + 1) % LEN;
        self.taps[self.at] = tap;
        let delay = (LOOP_FRAMES * f64::from(sample_rate) / unit.frame_rate_hz())
            .clamp(1.0, (LEN - 3) as f64);
        let (whole, frac) = (delay as usize, delay.fract() as f32);
        // points at delays `whole - 1 ..= whole + 2`, read at `1 + frac` among them
        let d = 1.0 + frac;
        let weights = [
            (d - 1.0) * (d - 2.0) * (d - 3.0) / -6.0,
            d * (d - 2.0) * (d - 3.0) / 2.0,
            d * (d - 1.0) * (d - 3.0) / -2.0,
            d * (d - 1.0) * (d - 2.0) / 6.0,
        ];
        let get = |back: usize| self.taps[(self.at + LEN - back) % LEN];
        [0, 1].map(|ch| {
            weights
                .iter()
                .enumerate()
                .map(|(k, w)| w * get(whole - 1 + k)[ch])
                .sum()
        })
    }

    /// Forgets the history (the delay was switched off).
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::super::LayerFxChain;
    use super::*;
    use crate::organ::FIRMWARE_FRAME_RATE_HZ;

    fn impulse(rate: f32, unit: DelayUnit, on: (bool, bool)) -> Vec<f32> {
        let mut d = FwDelayLoop::default();
        (0..12)
            .map(|n| d.process([f32::from(u8::from(n == 0)); 2], rate, unit, on)[0])
            .collect()
    }

    #[test]
    fn at_the_unit_rate_the_piano_tap_comes_two_frames_later() {
        let out = impulse(
            FIRMWARE_FRAME_RATE_HZ as f32,
            DelayUnit::Piano,
            (true, false),
        );
        assert!((out[2] - 1.0).abs() < 1e-6, "{out:?}");
        assert!(out
            .iter()
            .enumerate()
            .all(|(n, v)| n == 2 || v.abs() < 1e-6));
    }

    #[test]
    fn the_synth_and_organ_units_are_left_alone() {
        for unit in [DelayUnit::Synth, DelayUnit::Organ] {
            let out = impulse(48_000.0, unit, (true, false));
            assert_eq!((out[0], out[1..].iter().all(|&v| v == 0.0)), (1.0, true));
        }
    }

    #[test]
    fn the_other_units_switch_delays_two_frames_of_their_own_rate() {
        let organ = impulse(
            FIRMWARE_FRAME_RATE_HZ as f32,
            DelayUnit::Organ,
            (false, true),
        );
        assert!((organ[2] - 1.0).abs() < 1e-6, "{organ:?}");
        // a synth unit frame is half as long
        let synth = impulse(
            FIRMWARE_FRAME_RATE_HZ as f32,
            DelayUnit::Synth,
            (false, true),
        );
        assert!((synth[1] - 1.0).abs() < 1e-6, "{synth:?}");
        let piano = impulse(48_000.0, DelayUnit::Piano, (false, true));
        assert_eq!(piano[0], 1.0, "not the piano unit");
    }

    #[test]
    fn the_loss_of_the_read_stays_small() {
        let h = impulse(48_000.0, DelayUnit::Piano, (true, false));
        for (hz, floor) in [(10_000.0_f32, -0.4_f32), (15_000.0, -1.4)] {
            let w = std::f32::consts::TAU * hz / 48_000.0;
            let (mut re, mut im) = (0.0, 0.0);
            for (n, v) in h.iter().enumerate() {
                re += v * (w * n as f32).cos();
                im += v * (w * n as f32).sin();
            }
            let db = 10.0 * (re * re + im * im).log10();
            assert!(db > floor && db < 0.0, "{hz}: {db}");
        }
    }

    /// The wet output of a 48 kHz chain for one impulse.
    fn chain(unit: DelayUnit, latency: bool) -> (LayerFxChain, Vec<f32>) {
        let mut c = LayerFxChain::new(48_000.0);
        c.firmware_fx.delay_loop_latency = latency;
        c.delay_unit = unit;
        c.delay_enabled = true;
        c.delay_analog = false;
        c.delay_feedback = 0.8;
        c.delay_mix = 0.5;
        c.delay_time_ms = 10.0;
        c.snap_delay_time(120.0);
        let out = (0..1500)
            .map(|n| {
                let x = f32::from(u8::from(n == 0));
                c.process_delay(x, x, 120.0, 1.0 / 48_000.0)[0]
            })
            .collect();
        (c, out)
    }

    #[test]
    fn a_48_khz_chain_moves_only_the_piano_repeats() {
        let peak = |v: &[f32], from: usize| {
            (from..from + 100)
                .max_by(|&a, &b| v[a].abs().total_cmp(&v[b].abs()))
                .unwrap()
        };
        let (off, on) = (
            chain(DelayUnit::Piano, false).1,
            chain(DelayUnit::Piano, true).1,
        );
        assert_eq!(peak(&off, 450), peak(&on, 450), "the first echo stays");
        let moved = peak(&on, 1400) - peak(&off, 1400);
        assert!((4..=5).contains(&moved), "third echo, two loops: {moved}");
        assert_eq!(
            chain(DelayUnit::Synth, false).1,
            chain(DelayUnit::Synth, true).1
        );
    }

    #[test]
    fn switching_the_delay_off_clears_the_history() {
        let (mut c, _) = chain(DelayUnit::Piano, true);
        assert_ne!(c.fw_delay_loop, FwDelayLoop::default());
        c.delay_enabled = false;
        c.process_delay(0.0, 0.0, 120.0, 1.0 / 48_000.0);
        assert_eq!(c.fw_delay_loop, FwDelayLoop::default());
    }

    #[test]
    fn the_extra_length_is_the_captured_number_of_blocks() {
        let blocks = super::super::fw_params::fx_verified_words::int("delay_loop_blocks");
        assert_eq!(LOOP_FRAMES, 2.0 * blocks as f64);
    }
}
