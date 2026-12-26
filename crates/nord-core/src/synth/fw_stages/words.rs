//! The unison stages (SUPER 0 / 1 / 2..4, MULTI) with the P words the ARM writes
//! (`--synth-p verified`): sixteen unison ratios, the lane mix weights, `P[16]`, the MULTI
//! multiplier record and the spread word `s5 = Osc Ctrl`.
//!
//! The placeholder stages of `mod.rs` keep the ASSUMED constants; this mode reads
//! [`StageWords`] instead. Units per stage: `p_stage_words.rs`; parity with the Python stage
//! models: `tests_fw_stage_golden11.rs` (`tools/synth_stage_golden11.py`).
//!
//! Spec: `docs/specs/synth-engine.md` section 4.2; evidence `docs/research/synth-p-writer.md`.

use super::super::fw_super1::{fold_diff, SUPER1_VOICES};
use super::super::fw_super2::super24_sample_words;
use super::super::gain_dezip::SY_FRAME_RATE_HZ;
use super::super::p_stage_words::{spread_word, StageWords, WORD_VOICES};
use super::{fade, saw_diff, spread_u, FwStage, FwStageState};
use crate::phase_wrap::wrap_pos;

/// Both outputs of one unison voice loop: lane x is `own . s_x + cross . s_y`, lane y is
/// `own_y . s_y + cross_y . s_x`. `osc(phase, increment)` is the inline oscillator of the stage.
#[inline]
fn unison_mix(
    phases: [&mut [f32; 8]; 2],
    dt: f32,
    u: f32,
    voices: usize,
    w: &StageWords,
    osc: fn(f32, f32) -> f32,
) -> (f32, f32) {
    let [px, py] = phases;
    let (mut sum, mut sum_y) = (0.0, 0.0);
    for (j, (x, y)) in px.iter_mut().zip(py.iter_mut()).take(voices).enumerate() {
        let dx = dt * (w.ratios[0][j] * u + 1.0 - u);
        let dy = dt * (w.ratios[1][j] * u + 1.0 - u);
        let sx = osc(*x, dx);
        sum += w.own[j] * sx;
        *x = wrap_pos(*x + dx, 1.0);
        let sy = if w.cross[j] != 0.0 || w.own_y[j] != 0.0 {
            osc(*y, dy)
        } else {
            0.0
        };
        if w.cross[j] != 0.0 {
            sum += w.cross[j] * sy;
        }
        sum_y += w.own_y[j] * sy + w.cross_y[j] * sx;
        *y = wrap_pos(*y + dy, 1.0);
    }
    (sum, sum_y)
}

/// MULTI: three voices, increment `(r_v s5 + 1 - s5) oct_v r_0 f` (voice 0 without the first
/// factor), each with its own high-pitch fade folded into the weights (`0x243A3C`).
#[inline]
fn multi_mix(st: &mut FwStageState, dt: f32, i_sy: f32, s5: f32, w: &StageWords) -> (f32, f32) {
    let (mut sum, mut sum_y) = (0.0, 0.0);
    let phases = st.phases.iter_mut().zip(st.phases_y.iter_mut());
    for (v, (px, py)) in phases.take(3).enumerate() {
        let mult = |lane: usize| {
            let d = if v == 0 {
                1.0
            } else {
                w.ratios[lane][v] * s5 + 1.0 - s5
            };
            w.octaves[v] * d * w.ratios[lane][0]
        };
        let (mx, my) = (mult(0), mult(1));
        let (dx, dy) = (dt * mx, dt * my);
        // the fade belongs to the output lane, for its own and its crossed voice
        let (g, gy) = (fade(2.0 * i_sy * mx), fade(2.0 * i_sy * my));
        let sx = saw_diff(*px, dx);
        sum += g * w.own[v] * sx;
        *px = wrap_pos(*px + dx, 1.0);
        let sy = if w.cross[v] != 0.0 || w.own_y[v] != 0.0 {
            saw_diff(*py, dy)
        } else {
            0.0
        };
        if w.cross[v] != 0.0 {
            sum += g * w.cross[v] * sy;
        }
        sum_y += gy * (w.own_y[v] * sy + w.cross_y[v] * sx);
        *py = wrap_pos(*py + dy, 1.0);
    }
    (sum, sum_y)
}

/// Start phases of the sixteen unison voices (lane x `0..8`, lane y `8..16`).
///
/// ASSUMED: arbitrary, as the free running firmware phase words are. Picked as the pseudo-random
/// set (Python `random.Random(1369)`, two decimals) whose harmonic sums `|Sum exp(2 pi i k p)|`
/// for `k = 1..5` are 3.5 to 4.4, the value 4 = sqrt(16) of random phases, so the coherent
/// start (detune 0) is neither cancelling nor constructive.
const START_PHASES: [f32; 16] = [
    0.59, 0.29, 0.30, 0.10, 0.75, 0.01, 0.78, 0.75, 0.01, 0.88, 0.10, 0.15, 0.71, 0.65, 0.51, 0.74,
];

impl FwStageState {
    /// Voice state of the verified-words mode: the unison voices start spread over the cycle
    /// (`START_PHASES`) instead of coherent at phase 0.
    ///
    /// ASSUMED: the firmware voice phase words are free running state, not reset at key-on.
    /// EMPIRICAL support: the Super Saw lesson clip keeps its level within 1.2 dB from Detune 0 to
    /// 10 (`docs/research/synth-validation.md` s1), which a coherent start does not (the model
    /// falls 15 dB from ctrl 0 to 1).
    pub fn staggered() -> Self {
        let mut s = Self::default();
        let (xs, ys) = START_PHASES.split_at(8);
        s.phases.copy_from_slice(xs);
        s.phases_y.copy_from_slice(ys);
        let cyc = |p: f32| (f64::from(p) * 4_294_967_296.0) as u32;
        for (d, p) in s.s24.phase.iter_mut().zip(xs) {
            *d = cyc(*p);
        }
        for (d, p) in s.s24.phase_y.iter_mut().zip(ys) {
            *d = cyc(*p);
        }
        s
    }

    /// One sample of `stage` with the P words of the program, as the two output lanes `(x, y)`.
    /// Stages without unison words play as [`FwStageState::sample`] on both.
    #[inline]
    pub fn sample_words(
        &mut self,
        stage: FwStage,
        t: f32,
        dt: f32,
        freq_hz: f32,
        ctrl: f32,
        w: &StageWords,
    ) -> (f32, f32) {
        let i_sy = freq_hz / SY_FRAME_RATE_HZ * std::env::var("ISY").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        match stage {
            FwStage::Super => {
                let u = spread_u(spread_word(ctrl));
                let g = fade(2.0 * i_sy);
                let (a, b) = (&mut self.phases, &mut self.phases_y);
                let k = w.gain * g;
                let (x, y) = unison_mix([a, b], dt, u, WORD_VOICES, w, saw_diff);
                (k * x, k * y)
            }
            FwStage::Super1 => {
                let u = spread_u(spread_word(ctrl));
                let g = fade(2.0 * i_sy);
                let (a, b) = (&mut self.phases, &mut self.phases_y);
                let k = w.gain * g;
                let (x, y) = unison_mix([a, b], dt, u, SUPER1_VOICES, w, fold_diff);
                (k * x, k * y)
            }
            FwStage::Multi => {
                let (x, y) = multi_mix(self, dt, i_sy, spread_word(ctrl), w);
                (w.gain * x, w.gain * y)
            }
            FwStage::Super24 => super24_sample_words(&mut self.s24, dt, i_sy, ctrl, w),
            _ => {
                let s = self.sample(stage, t, dt, freq_hz, ctrl);
                (s, s)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::p_unison::stage_unison;
    use super::super::super::p_words::type_of;
    use super::*;

    fn run(stage: FwStage, cat: u8, wave: u8, ctrl: f32, n: usize) -> Vec<f32> {
        let w = StageWords::for_wave(cat, wave).unwrap();
        let mut s = FwStageState::default();
        let dt = 220.0 / 48_000.0;
        (0..n)
            .map(|_| s.sample_words(stage, 0.0, dt, 220.0, ctrl, &w).0)
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// `(category, wave, stage, Unison)` of `tools/synth_stage_golden11.py`, in case order.
    const CASES: [(u8, u8, FwStage, usize); 8] = [
        (6, 0, FwStage::Super, 0),
        (6, 1, FwStage::Super1, 0),
        (5, 0, FwStage::Multi, 0),
        (5, 4, FwStage::Multi, 0),
        (5, 2, FwStage::Multi, 0),
        (6, 0, FwStage::Super, 2),
        (5, 0, FwStage::Multi, 2),
        (5, 4, FwStage::Multi, 3),
    ];

    /// Start phase of voice `j` of `lane` in case `n` (`phase_word` of the generator).
    fn start_phase(n: usize, lane: usize, j: usize) -> f64 {
        let k = (n * 16 + lane * 8 + j) as u32;
        f64::from(k.wrapping_mul(0x02F1_B3C5).wrapping_add(12_345) & 0xFFFF_FF00) / 4_294_967_296.0
    }

    #[test]
    fn matches_the_python_stage_models_fed_the_arm_words() {
        use super::super::super::tests_fw_stage_golden11 as gold;
        // worst deviation of the Unison 0 cases and of the Unison cases
        let mut worst = [0.0f32; 2];
        for (row, &case) in gold::CASE.iter().enumerate() {
            let (cat, wave, stage, unison) = CASES[case as usize];
            let t = type_of(cat, wave).unwrap();
            let w = stage_unison(t).unwrap().words[unison];
            if unison == 0 {
                assert_eq!(w, StageWords::for_wave(cat, wave).unwrap());
            }
            let dt = f32::from_bits(gold::DT[row]);
            let s5 = f32::from_bits(gold::S5[row]);
            let mut st = FwStageState::default();
            // the model computes sample k from `phase + k inc`: start one increment ahead
            let inc = |lane: usize, j: usize| {
                let (rho, d) = (w.ratios[lane][j], dt);
                let u = if stage == FwStage::Multi {
                    0.0
                } else {
                    spread_u(s5)
                };
                match stage {
                    FwStage::Multi if j == 0 => d * w.octaves[0] * w.ratios[lane][0],
                    FwStage::Multi => {
                        let dd = rho * s5 + 1.0 - s5;
                        d * dd * w.octaves.get(j).copied().unwrap_or(1.0) * w.ratios[lane][0]
                    }
                    _ => d * (rho * u + 1.0 - u),
                }
            };
            let phases = st.phases.iter_mut().zip(st.phases_y.iter_mut());
            for (j, (px, py)) in phases.enumerate() {
                let (x, y) = (
                    start_phase(case as usize, 0, j),
                    start_phase(case as usize, 1, j),
                );
                *px = wrap_pos((x + f64::from(inc(0, j))) as f32, 1.0);
                *py = wrap_pos((y + f64::from(inc(1, j))) as f32, 1.0);
            }
            for k in 0..4 {
                let (x, y) = st.sample_words(stage, 0.0, dt, dt * SY_FRAME_RATE_HZ, s5, &w);
                let want = |out: &[u32]| f32::from_bits(out[4 * row + k]);
                let dev = (x - want(&gold::OUT))
                    .abs()
                    .max((y - want(&gold::OUT_Y)).abs());
                let w = &mut worst[usize::from(unison != 0)];
                *w = w.max(dev);
            }
        }
        // The models keep fixed point phases, the port floats, and a wide spread near a saw edge
        // shows it. The Unison cases have their own start phases: with the Unison 0 words the
        // phases of case 5 already deviate 6.6e-4. A wrong lane weight is off by over 0.05.
        assert!(worst[0] < 5e-4, "worst deviation {}", worst[0]);
        assert!(worst[1] < 1e-3, "worst deviation {}", worst[1]);
    }

    #[test]
    fn words_stages_are_finite_bounded_and_deterministic() {
        for (stage, c, v) in [
            (FwStage::Super, 6, 0),
            (FwStage::Super1, 6, 1),
            (FwStage::Super24, 6, 3),
            (FwStage::Multi, 5, 0),
            (FwStage::Multi, 5, 2),
        ] {
            let a = run(stage, c, v, 0.6, 3000);
            assert!(
                a.iter().all(|x| x.is_finite() && x.abs() < 2.0),
                "{stage:?}"
            );
            assert!(rms(&a) > 0.01, "{stage:?} silent");
            assert_eq!(a, run(stage, c, v, 0.6, 3000));
        }
    }

    #[test]
    fn super_unison_has_the_level_of_one_oscillator_at_p16() {
        // sixteen voices of weight 1/16: random-phase sum, RMS near a single saw x P[16] x 1.0
        let x = run(FwStage::Super, 6, 0, 0.5, 8000);
        let r = rms(&x);
        assert!((0.1..0.5).contains(&r), "rms {r}");
    }

    #[test]
    fn other_stages_fall_through_to_the_plain_sample() {
        let w = StageWords::for_wave(6, 0).unwrap();
        let (mut a, mut b) = (FwStageState::default(), FwStageState::default());
        for _ in 0..50 {
            let (x, side) = a.sample_words(FwStage::Noise, 0.0, 0.0, 0.0, 0.0, &w);
            assert_eq!(x.to_bits(), side.to_bits());
            let y = b.sample(FwStage::Noise, 0.0, 0.0, 0.0, 0.0);
            assert_eq!(x.to_bits(), y.to_bits());
        }
    }

    #[test]
    fn staggered_start_keeps_the_super_level_flat_over_the_spread() {
        // coherent voices fall 15 dB from ctrl 0 to 1; the staggered start stays within 6 dB
        let w = StageWords::for_wave(6, 0).unwrap();
        let level = |ctrl: f32, mk: fn() -> FwStageState| {
            let mut s = mk();
            let dt = 220.0 / 48_000.0;
            let x: Vec<f32> = (0..9000)
                .map(|_| s.sample_words(FwStage::Super, 0.0, dt, 220.0, ctrl, &w).0)
                .collect();
            rms(&x[1000..])
        };
        let (a, b) = (
            level(0.0, FwStageState::staggered),
            level(1.0, FwStageState::staggered),
        );
        assert!((20.0 * (a / b).log10()).abs() < 6.0, "{a} {b}");
        let c = level(0.0, FwStageState::default);
        assert!(c > 1.5 * a, "coherent start is louder: {c} {a}");
    }

    #[test]
    fn unison_rows_split_the_lanes_of_multi_and_super() {
        for (stage, cat, wave) in [(FwStage::Multi, 5, 0), (FwStage::Super, 6, 0)] {
            let words = stage_unison(type_of(cat, wave).unwrap()).unwrap().words;
            let width = |unison: usize| {
                let mut s = FwStageState::staggered();
                let dt = 220.0 / 48_000.0;
                let (mut mid, mut side) = (0.0, 0.0);
                for _ in 0..9000 {
                    let (x, y) = s.sample_words(stage, 0.0, dt, 220.0, 0.5, &words[unison]);
                    mid += (x + y) * (x + y);
                    side += (x - y) * (x - y);
                }
                side / mid
            };
            assert!(width(0) < 1e-9, "{stage:?} {}", width(0));
            assert!(width(3) > 0.01, "{stage:?} {}", width(3));
        }
    }

    /// The stage model is symmetric: swapping the lanes (phases, ratios and weights) swaps the
    /// outputs. SUPER 2..4 has no golden of its word mix, so this pins its lane y to lane x.
    #[test]
    fn super24_lane_y_mirrors_lane_x() {
        let w = stage_unison(type_of(6, 2).unwrap()).unwrap().words[2];
        assert_ne!(w.own, w.cross);
        let mirrored = StageWords {
            ratios: [w.ratios[1], w.ratios[0]],
            own: w.own_y,
            cross: w.cross_y,
            own_y: w.own,
            cross_y: w.cross,
            ..w
        };
        let mut a = FwStageState::staggered();
        let mut b = a;
        std::mem::swap(&mut b.s24.phase, &mut b.s24.phase_y);
        let mut differ = false;
        for _ in 0..2000 {
            let (x, y) = a.sample_words(FwStage::Super24, 0.0, 0.01, 440.0, 0.6, &w);
            let (mx, my) = b.sample_words(FwStage::Super24, 0.0, 0.01, 440.0, 0.6, &mirrored);
            assert!((x - my).abs() < 1e-6 && (y - mx).abs() < 1e-6);
            differ |= (x - y).abs() > 1e-3;
        }
        assert!(differ);
    }

    #[test]
    fn spread_widens_the_unison_beat() {
        let a = run(FwStage::Super, 6, 0, 0.0, 4000);
        let b = run(FwStage::Super, 6, 0, 1.0, 4000);
        assert_ne!(a, b);
    }
}
