//! The reverb at the rate the firmware calls it (`FirmwareFx::reverb_call_rate`, bean `ns4-atf2`,
//! `docs/research/reverb-call-rate.md`).
//!
//! Every FX unit makes one stage call per DSP pass (21,701 a second). A synth unit hands the
//! 4-frame routine (`0x120FDB`, `0x12417E`) 4 frames at `2F`; a piano unit hands the 2-frame
//! routine (`0x1211C1`, `0x12435C`) 2 frames at `F`. Both call the reverb core once, twice as
//! often as the 4-frame routine run at `F`, which therefore rang twice as long.
//!
//! VERIFIED: the call counts and unit rates (`docs/research/fx-unit-rates.md`, `tools/fx_delay_unit_rate.py`)
//! and the routine listings (`docs/research/reverb-stage-gain.md` s4,
//! `docs/research/fx-reverb-leslie.md` s6). The engine stream is at `F` here (behind the reverb
//! rate matcher), so a synth unit doubles it and halves the result: ASSUMED design, the firmware
//! synth voices run at `2F` natively. Only the wet signal goes through the two converters: the
//! routine's dry part (its input times its dry gain) is taken out at `2F` and added back at `F`,
//! 4 frames late as the unconverted routine has it.

use super::fw_ext40::Fp;
use super::fw_reverb::{Frame, Reverb};
use super::fw_rvb_wrap::mix2_regs;
use super::fw_rvbm::ReverbMulti;
use super::fw_rvbm_words::CTX;

/// The unit whose reverb routine a chain runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum RvbUnit {
    /// Not a measured unit (organ layers, the GLOBAL reverb): the 4-frame routine at `F`.
    #[default]
    Unmeasured,
    /// 4-frame routine at `2F`.
    Synth,
    /// 2-frame routine at `F`.
    Piano,
}

/// Odd taps `h[1], h[3], ..` of the half-band low-pass (`h[0] = 0.5`, even taps zero).
///
/// ASSUMED design choice (the firmware needs no converter): a Blackman-windowed
/// `0.5 sinc(n / 2)`, scaled so the odd taps of both sides sum to 0.5. Flat within 0.05 dB to a
/// quarter of `F`, checked by `the_doubler_is_flat_in_the_pass_band`.
const HALF_TAPS: usize = 8;

fn taps() -> [f32; HALF_TAPS] {
    let span = (2 * HALF_TAPS) as f64;
    let mut h = [0.0f64; HALF_TAPS];
    for (k, v) in h.iter_mut().enumerate() {
        let n = (2 * k + 1) as f64;
        let x = std::f64::consts::PI * n / 2.0;
        let w = std::f64::consts::PI * n / span;
        *v = 0.5 * (x.sin() / x) * (0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos());
    }
    let scale = 0.25 / h.iter().sum::<f64>();
    h.map(|v| (v * scale) as f32)
}

/// Input history of the 2x up sampler.
const UP: usize = 2 * HALF_TAPS;
/// History of the 2x down sampler, in frames at `2F`.
const DOWN: usize = 4 * HALF_TAPS;

/// Buffers of the rate the firmware calls the reverb at: no allocation.
#[derive(Debug, Clone)]
pub(super) struct CallRate {
    taps: [f32; HALF_TAPS],
    up: [Frame; UP],
    down: [Frame; DOWN],
    up_at: usize,
    down_at: usize,
    inp: [Frame; 2],
    out: [Frame; 2],
    n: usize,
    /// The 4-frame block being filled at `2F`, and the wet frames of the last one.
    block: [Frame; 4],
    wet: [Frame; 4],
    fill: usize,
    /// The dry signal at `F`, 4 frames long, and the routine's dry gain.
    dry: [Frame; 4],
    dry_at: usize,
    gain: [f32; 2],
}

impl Default for CallRate {
    fn default() -> Self {
        Self {
            taps: taps(),
            up: [[0.0; 2]; UP],
            down: [[0.0; 2]; DOWN],
            up_at: 0,
            down_at: 0,
            inp: [[0.0; 2]; 2],
            out: [[0.0; 2]; 2],
            n: 0,
            block: [[0.0; 2]; 4],
            wet: [[0.0; 2]; 4],
            fill: 0,
            dry: [[0.0; 2]; 4],
            dry_at: 0,
            gain: [0.0; 2],
        }
    }
}

impl CallRate {
    /// One frame at `F` through a 4-frame routine that runs at `2F`. `routine` processes the
    /// block in place and returns its dry gain per channel.
    pub(super) fn doubled(
        &mut self,
        x: Frame,
        mut routine: impl FnMut(&mut [Frame; 4]) -> [f32; 2],
    ) -> Frame {
        self.up[self.up_at] = x;
        self.up_at = (self.up_at + 1) % UP;
        // the history, oldest first: `at(HALF_TAPS - 1)` is the frame the pair is centred on
        let at = |k: usize| self.up[(self.up_at + k) % UP];
        let on = at(HALF_TAPS - 1);
        let mut between = [0.0f32; 2];
        for (k, h) in self.taps.iter().enumerate() {
            let (a, b) = (at(HALF_TAPS - 1 - k), at(HALF_TAPS + k));
            for c in 0..2 {
                between[c] += 2.0 * h * (a[c] + b[c]);
            }
        }
        for frame in [on, between] {
            self.down[self.down_at] = self.wet[self.fill];
            self.down_at = (self.down_at + 1) % DOWN;
            self.block[self.fill] = frame;
            self.fill += 1;
            if self.fill == 4 {
                self.fill = 0;
                let inp = self.block;
                self.gain = routine(&mut self.block);
                for (w, (out, x)) in self.wet.iter_mut().zip(self.block.iter().zip(&inp)) {
                    *w = [0, 1].map(|c| out[c] - x[c] * self.gain[c]);
                }
            }
        }
        let at = |k: usize| self.down[(self.down_at + k) % DOWN];
        let mid = DOWN - 2 * HALF_TAPS;
        let mut y = at(mid).map(|v| 0.5 * v);
        for (k, h) in self.taps.iter().enumerate() {
            let (a, b) = (at(mid - 2 * k - 1), at(mid + 2 * k + 1));
            for c in 0..2 {
                y[c] += h * (a[c] + b[c]);
            }
        }
        let dry = std::mem::replace(&mut self.dry[self.dry_at], x);
        self.dry_at = (self.dry_at + 1) % 4;
        [0, 1].map(|c| y[c] + dry[c] * self.gain[c])
    }

    /// One frame at `F` through a 2-frame routine, 2 frames late.
    pub(super) fn paired(&mut self, x: Frame, routine: impl FnOnce(&mut [Frame; 2])) -> Frame {
        let y = self.out[self.n];
        self.inp[self.n] = x;
        self.n += 1;
        if self.n == 2 {
            self.n = 0;
            let mut block = self.inp;
            routine(&mut block);
            self.out = block;
        }
        y
    }
}

impl<F: Fp> Reverb<F> {
    /// One call of the routine `0x12435C` on 2 frames: the core on them directly, then
    /// `out = in * c[0x15] + wet`.
    pub fn process_block2(&mut self, frames: &mut [Frame; 2]) {
        let core = self.core_mut();
        let wet = core.run_regs(frames[0].map(f32::to_bits), frames[1].map(f32::to_bits));
        let gain = f32::from_bits(core.ctx(0x15));
        mix2_regs(frames, gain, wet);
    }
}

impl<F: Fp> Reverb<F> {
    /// The dry gain of the last call: the smoothed `c[0x15]`.
    pub(super) fn dry_gain(&mut self) -> [f32; 2] {
        [f32::from_bits(self.core_mut().ctx(0x15)); 2]
    }
}

impl<F: Fp> ReverbMulti<F> {
    /// The dry gain of the last call: `c[-28]` times the output scales `c[42]`, `c[43]`.
    pub(super) fn dry_gain(&mut self) -> [f32; 2] {
        let core = self.core_mut();
        let dry = f32::from_bits(core.rd(CTX - 28));
        [CTX + 42, CTX + 43].map(|a| dry * f32::from_bits(core.rd(a)))
    }

    /// One call of the routine `0x1211C1` on 2 frames.
    pub fn process_block2(&mut self, frames: &mut [Frame; 2]) {
        // the idle skip counts 4-frame calls: settle any before the state moves another way
        self.before_change();
        self.core_mut().rvbm_piano(frames);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn the_doubler_is_flat_in_the_pass_band() {
        for cycles_per_frame in [0.01f32, 0.1, 0.2, 0.25] {
            let mut r = CallRate::default();
            let out: Vec<f32> = (0..5000)
                .map(|n| {
                    let x = (TAU * cycles_per_frame * n as f32).sin();
                    // no dry gain: the whole block counts as wet
                    r.doubled([x; 2], |_| [0.0; 2])[0]
                })
                .skip(1000)
                .collect();
            let power = out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32;
            let db = 10.0 * (2.0 * power).log10();
            assert!(db.abs() < 0.1, "{cycles_per_frame}: {db} dB");
        }
    }

    #[test]
    fn the_dry_signal_skips_the_converters_and_keeps_its_place_and_level() {
        let mut r = CallRate::default();
        let out: Vec<Frame> = (0..64)
            .map(|k| {
                r.doubled([f32::from(k == 0), -f32::from(k == 0)], |b| {
                    for f in b.iter_mut() {
                        *f = [f[0] * 0.5, f[1] * 0.5];
                    }
                    [0.5; 2]
                })
            })
            .collect();
        // the 4-frame routine at `F` has the impulse at frame 4
        for (k, f) in out.iter().enumerate() {
            let want = if k == 4 { [0.5, -0.5] } else { [0.0; 2] };
            assert_eq!(*f, want, "frame {k}");
        }
    }

    #[test]
    fn the_doubler_calls_the_routine_every_second_frame_and_the_pair_is_two_frames_late() {
        let mut r = CallRate::default();
        let mut calls = 0;
        for _ in 0..10 {
            r.doubled([0.0; 2], |_| {
                calls += 1;
                [0.0; 2]
            });
        }
        assert_eq!(calls, 5);
        let out: Vec<f32> = (0..6).map(|n| r.paired([n as f32; 2], |_| {})[0]).collect();
        assert_eq!(out, [0.0, 0.0, 0.0, 1.0, 2.0, 3.0]);
    }

    /// Calls from an impulse until the last output above `floor` of the peak.
    fn ring(mut call: impl FnMut(f32) -> f32) -> usize {
        let out: Vec<f32> = (0..40_000).map(|k| call(f32::from(k == 0))).collect();
        let peak = out.iter().skip(8).fold(0.0f32, |m, v| m.max(v.abs()));
        out.iter().rposition(|v| v.abs() > peak * 1e-2).unwrap_or(0)
    }

    #[test]
    fn a_two_frame_call_advances_the_core_like_a_four_frame_call() {
        // one core call each: the tail ends at about the same call index, so half the frames
        for rvb_type in [4usize, 8] {
            let mut four = ReverbMulti::<f32>::new(rvb_type).expect("type");
            let mut two = ReverbMulti::<f32>::new(rvb_type).expect("type");
            let a = ring(|x| {
                let mut f = [[x; 2], [0.0; 2], [0.0; 2], [0.0; 2]];
                four.process_block4(&mut f);
                f[0][0]
            });
            let b = ring(|x| {
                let mut f = [[x; 2], [0.0; 2]];
                two.process_block2(&mut f);
                f[0][0]
            });
            let ratio = a as f32 / b as f32;
            assert!((0.7..1.4).contains(&ratio), "type {rvb_type}: {a} {b}");
        }
    }

    #[test]
    fn the_spring_two_frame_call_mixes_the_dry_frames() {
        let mut r = Reverb::<f32>::new(0);
        r.set_amount(0.0, true);
        let mut f = [[0.5, -0.5], [0.25, -0.25]];
        r.process_block2(&mut f);
        assert!((f[0][0] - 0.5).abs() < 1e-3 && (f[1][1] + 0.25).abs() < 1e-3);
    }
}
