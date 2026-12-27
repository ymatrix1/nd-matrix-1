//! Firmware stages of the four ANALOG waves no factory program selects (opt-in
//! `--synth-fw-rare-waves`, `SynthLayer::fw_rare_waves`): SUB OSC 1 (`0x121867`), SUB OSC 2
//! (`0x1219C3`), SYNC 0 (`0x12255D`) and SHAPE SINE 6 (`0x1230DF`).
//!
//! Spec: `docs/specs/synth-engine.md` section 4.3; evidence
//! `docs/research/synth-stage-models-rare.md`; bit-exact Python models `tools/synth_stage_rare.py`
//! (1600 of 1600 oracle words each), goldens `tools/synth_stage_golden_rare.py` ->
//! `tests_fw_rare_golden.rs`.
//!
//! `t` is the phase in cycles, `u` the sub phase the voice keeps itself, `dt` the render increment
//! in cycles per sample, `i_sy` the increment in cycles per SY frame (`a = 2 i_sy`), `s5` the Osc
//! Ctrl word. `sine(p)` is the helper `0x12522E`, `-cos(2 pi p)`.

use std::f32::consts::TAU;

use super::fw_shape::signed_phase;
use super::fw_sine_warps::{sine_fade, sine_poly};
use super::fw_stages::{fade, saw_diff};
use super::fw_sync::sync_ratio;

/// VERIFIED (listing `0x24333C`, oracle): SUB OSC 1 falls as `1 - 0.15 s5`.
/// Checked by `sub_noise_and_saw_constants_are_the_image_words` and
/// `tests::sub_oscillators_match_the_oracle_models`.
const SUB1_MIX: f32 = f32::from_bits(0x3E19_999A);
/// VERIFIED (listing `0x246226..0x246240`, oracle): SHAPE SINE 6 `k = s5 max(0, 0.98 - 8 a)`.
/// Checked by `sub_noise_and_saw_constants_are_the_image_words` and
/// `sync_and_shape_sine_match_the_oracle_models`.
const SS6_TOP: f32 = f32::from_bits(0x3F7A_E148);
/// VERIFIED (listing `0x246226..0x246240`, oracle): the slope of that `k` against `a`, checked by
/// `sync_and_shape_sine_match_the_oracle_models`.
const SS6_SLOPE: f32 = 8.0;
/// VERIFIED (listing `0x246246`, oracle): SHAPE SINE 6 falls as `1 - 0.7 k`.
/// Checked by `sub_noise_and_saw_constants_are_the_image_words` and
/// `sync_and_shape_sine_match_the_oracle_models`.
const SS6_DAMP: f32 = f32::from_bits(0x3F33_3333);
/// VERIFIED (listing `0x244B9C`): the SYNC 0 offset is `1 / 4` where its denominator is zero, the
/// limit of the formula at a ratio of 1. ASSUMED: the `1e-4` guard of the `f32` form.
/// The quarter is checked by `tests::the_sync_zero_offset_is_a_quarter_at_ratio_one`.
const SYNC0_FLAT: f32 = 1e-4;

#[inline]
fn sine(p: f32) -> f32 {
    sine_poly(2.0 * signed_phase(p))
}

/// SUB OSC 1: a saw at the pitch (`1 - s5`) and a three-quarter pulse two octaves below (`s5`).
/// `u` advances `dt / 4` per sample.
#[inline]
pub fn sub1_core(u: f32, dt: f32, i_sy: f32, s5: f32) -> f32 {
    let saw = (1.0 - s5) * fade(2.0 * i_sy) * saw_diff(4.0 * u, dt);
    let edge = 0.25 * dt;
    let pulse = s5 * fade(0.5 * i_sy) * (saw_diff(u, edge) - saw_diff(u + 0.25, edge));
    (saw + pulse) * (1.0 - SUB1_MIX * s5)
}

/// SUB OSC 2: a saw at the pitch (`1 - s5`) and a sine one octave below (`s5`). `u` advances
/// `dt / 2` per sample. ASSUMED: the fade of the sine takes the pitch word of a ratio of 1.
#[inline]
pub fn sub2_core(u: f32, dt: f32, i_sy: f32, s5: f32) -> f32 {
    let saw = (1.0 - s5) * fade(2.0 * i_sy) * saw_diff(2.0 * u, dt);
    saw + s5 * fade(i_sy) * sine(u + 0.25)
}

/// The constant that SYNC 0 adds at the ratio `h`: `sine(h / 2 + 1 / 4) / (2 pi h (1 - h^2))`.
#[inline]
fn sync0_offset(h: f32) -> f32 {
    let den = TAU * h * (1.0 - h * h);
    if den.abs() < SYNC0_FLAT {
        0.25
    } else {
        sine(0.5 * h + 0.25) / den
    }
}

/// SYNC 0: a sine at `h` times the pitch, restarted each cycle and windowed by the master sine.
#[inline]
pub fn sync0_core(t: f32, i_sy: f32, s5: f32) -> f32 {
    let h = sync_ratio(s5);
    let synced = sine(0.5 * signed_phase(t) * h);
    let window = 0.5 - 0.5 * sine(t);
    (window * synced + sync0_offset(h)) * fade(h * 2.0 * i_sy)
}

/// SHAPE SINE 6: `cos / (1 + k^2 + 2 k sin 2x)`, a sine bent towards a resonant shape.
#[inline]
pub fn shape_sine6_core(t: f32, i_sy: f32, s5: f32) -> f32 {
    let a = 2.0 * i_sy;
    let k = (SS6_TOP - SS6_SLOPE * a).max(0.0) * s5;
    let den = 1.0 + k * k + 2.0 * k * sine(2.0 * t);
    sine(t + 0.25) / den * sine_fade(a) * (1.0 - SS6_DAMP * k)
}

#[cfg(test)]
mod tests {
    use super::super::tests_fw_rare_golden as gold;
    use super::*;

    /// Largest absolute difference over one grid. The bounds asserted below are the `f32` rounding
    /// where the curves are steep: largest seen 4.6e-5 (SUB 1, pulse edge), 7.9e-6 (SUB 2),
    /// 1.1e-6 (SYNC 0), 9.0e-5 (SHAPE SINE 6, peak at `s5` 1).
    fn worst(
        (phase, dt, shape, out): (&[u32], &[u32], &[u32], &[u32]),
        core: impl Fn(f32, f32, f32) -> f32,
    ) -> f32 {
        let f = f32::from_bits;
        (0..out.len())
            .map(|i| (core(f(phase[i]), f(dt[i]), f(shape[i])) - f(out[i])).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn the_sync_zero_offset_is_a_quarter_at_ratio_one() {
        assert_eq!(sync0_offset(1.0), 0.25);
        assert!((sync0_offset(1.001) - 0.25).abs() < 1e-3);
    }

    #[test]
    fn sub_oscillators_match_the_oracle_models() {
        let one = worst(
            (
                &gold::SUB1_PHASE,
                &gold::SUB1_DT,
                &gold::SUB1_SHAPE,
                &gold::SUB1_OUT,
            ),
            |u, dt, s| sub1_core(u, dt, dt, s),
        );
        assert!(one < 1e-4, "SUB 1 {one}");
        let two = worst(
            (
                &gold::SUB2_PHASE,
                &gold::SUB2_DT,
                &gold::SUB2_SHAPE,
                &gold::SUB2_OUT,
            ),
            |u, dt, s| sub2_core(u, dt, dt, s),
        );
        assert!(two < 2e-5, "SUB 2 {two}");
    }

    #[test]
    fn sync_and_shape_sine_match_the_oracle_models() {
        let sync = worst(
            (
                &gold::SYNC0_PHASE,
                &gold::SYNC0_DT,
                &gold::SYNC0_SHAPE,
                &gold::SYNC0_OUT,
            ),
            sync0_core,
        );
        assert!(sync < 5e-6, "SYNC 0 {sync}");
        let sine = worst(
            (
                &gold::SS6_PHASE,
                &gold::SS6_DT,
                &gold::SS6_SHAPE,
                &gold::SS6_OUT,
            ),
            shape_sine6_core,
        );
        assert!(sine < 2e-4, "SHAPE SINE 6 {sine}");
    }

    #[test]
    fn cores_stay_finite_and_bounded_over_the_knob_and_pitch_range() {
        for s5 in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            for dt in [0.0005f32, 0.01, 0.1, 0.45] {
                for k in 0..256 {
                    let t = k as f32 / 256.0;
                    for y in [
                        sub1_core(t, dt, dt, s5),
                        sub2_core(t, dt, dt, s5),
                        sync0_core(t, dt, s5),
                        shape_sine6_core(t, dt, s5),
                    ] {
                        assert!(y.is_finite() && y.abs() < 30.0, "{s5} {dt} {k}: {y}");
                    }
                }
            }
        }
    }

    /// Samples of a held note of the ANALOG wave `(category, wave)`, with the switch `on`.
    fn layer_samples(category: u8, wave: u8, on: bool) -> Vec<f32> {
        use super::super::{FwStage, SynthChain, SynthLayer};
        let mut s = SynthLayer::new(48_000.0);
        s.chain = SynthChain::FirmwareStrip;
        s.strip_stage = FwStage::from_category_wave(category, wave);
        s.strip_stages = true;
        s.supersaw_detune = 0.6;
        s.fw_rare_waves = on;
        s.note_on(57, 100);
        (0..2_400).map(|_| s.render_frame()[0]).collect()
    }

    #[test]
    fn the_stages_play_only_with_the_switch() {
        use super::super::FwStage;
        for (category, wave) in [(1, 1), (1, 2), (2, 0), (4, 6)] {
            assert!(FwStage::from_category_wave(category, wave).is_some_and(|s| s.is_rare()));
            let off = layer_samples(category, wave, false);
            // without the switch the layer is one with no stage at all
            assert_eq!(off, layer_samples(8, 0, false), "({category}, {wave})");
            let on = layer_samples(category, wave, true);
            assert!(off != on, "({category}, {wave})");
            assert!(on.iter().all(|y| y.is_finite()) && on.iter().any(|y| y.abs() > 1e-3));
        }
    }
}
