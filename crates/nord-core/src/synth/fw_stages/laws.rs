//! Shared laws of the firmware ANALOG stages: noise generator, spread law, high-pitch fade and
//! the inline saw / Shape Square helpers.
//!
//! Split out of `fw_stages` (code-structure rule); behaviour unchanged. Spec:
//! `docs/specs/synth-engine.md` section 4.3; evidence `docs/research/synth-stage-models.md`.

use super::super::fw_shape::signed_phase;
use super::super::hw_saw::{SAW_A, SAW_B, SAW_C};

/// VERIFIED: LCG multiplier `DM(0xE08C8)` of the image (`tools/synth_stage_noise.py`).
const NOISE_MULT: i32 = 0x0BB3_8435;
/// VERIFIED: LCG increment `DM(0xE08C9)`.
/// Checked by `sub_noise_and_saw_constants_are_the_image_words` and
/// `tests::noise_matches_the_python_model_bit_for_bit`.
const NOISE_INC: i32 = 0x3619_636B;
/// VERIFIED (ORG core 2 image word `DM(0xB2EF9)`): initial generator state of lane x. The other
/// synth voice DSPs differ (ORG core 1 holds 1 and 2, PNO core 2 holds 5 and 6); the engine uses
/// the ORG core 2 seeds for every voice.
/// Checked by `sub_noise_and_saw_constants_are_the_image_words` and
/// `tests::noise_matches_the_python_model_bit_for_bit`.
pub const NOISE_SEED: u32 = 3;
/// VERIFIED: the Shape Square helper amplitude `R6 = 0x3F333333`.
/// Checked by `sub_noise_and_saw_constants_are_the_image_words` and
/// `tests::shape_square_matches_the_python_model_golden_grid`.
const SQUARE_AMP: f32 = 0.7;
/// VERIFIED: the Shape Square width closes as `1 - min(1, 5.5 a)` (`0x40B00000`).
/// Checked by `sub_noise_and_saw_constants_are_the_image_words` and
/// `tests::shape_square_matches_the_python_model_golden_grid`.
const SQUARE_FADE: f32 = 5.5;
/// VERIFIED: spread law `u = 0.35 (t + 2 t^4)`, `t = s5 + 0.06`.
/// Checked by `sub_noise_and_saw_constants_are_the_image_words`.
const SPREAD_OFFSET: f32 = 0.06;
const SPREAD_SCALE: f32 = 0.35;
/// ASSUMED: the SUPER voice ratios (P block, unknown): a symmetric spread `-1..1` around the pitch.
pub const SUPER_RATIOS: [f32; 8] = [-1.0, -0.714, -0.429, -0.143, 0.143, 0.429, 0.714, 1.0];
/// ASSUMED: spread word of SUPER at Osc Ctrl 0..1 is `0.1 ctrl` (the hardware scale is open).
pub const SUPER_SPREAD_MAX: f32 = 0.1;
/// VERIFIED (image words `DM(0xC1596..0xC1598)`): the idle MULTI voice multipliers (octaves).
/// Checked by `sub_noise_and_saw_constants_are_the_image_words`.
pub const MULTI_OCTAVES: [f32; 3] = [1.0, 2.0, 0.5];

/// One LCG step of the noise generator (32-bit wrap).
#[inline]
pub fn noise_step(state: u32) -> u32 {
    (state as i32)
        .wrapping_mul(NOISE_MULT)
        .wrapping_add(NOISE_INC) as u32
}

/// `s 2^-31` as the stage stores it: the integer converted to float and truncated to the 24-bit
/// significand of a memory word.
#[inline]
pub fn noise_sample(state: u32) -> f32 {
    let v = state as i32;
    let mag = v.unsigned_abs();
    let extra = (32 - mag.leading_zeros()).saturating_sub(24);
    let t = (mag >> extra) << extra;
    let f = t as f32 * (1.0 / 2_147_483_648.0);
    if v < 0 {
        -f
    } else {
        f
    }
}

/// High-pitch fade `g = C (B + clip(A - a, +-B))` of the saw helpers, `a = 2 i_sy`.
#[inline]
pub(in crate::synth) fn fade(a: f32) -> f32 {
    SAW_C * (SAW_B + (SAW_A - a).clamp(-SAW_B, SAW_B))
}

/// The inline saw of the unison stages, `copysign(w^2, xo) - xo` (a falling band-limited saw
/// with the sign of the firmware stage output), for the phase `p` (cycles) and the increment `dt`
/// (cycles per sample).
#[inline]
pub fn saw_diff(p: f32, dt: f32) -> f32 {
    let xf = signed_phase(p);
    let xo = signed_phase(p + 0.5);
    let w = 1.0 - (xf.abs() * 0.25 / dt.max(1e-6)).min(1.0);
    (w * w).copysign(xo) - xo
}

/// Detune amount `u` of the SUPER / MULTI spread word `s5`.
#[inline]
pub fn spread_u(s5: f32) -> f32 {
    let t = s5 + SPREAD_OFFSET;
    let q = t * t;
    SPREAD_SCALE * (t + 2.0 * q * q)
}

/// One sample of one Shape Saw oscillator (stage `0x12169D`): two half-amplitude saws, the second
/// `s5 / 2` cycles behind, so the knob goes from a saw to the saw an octave up.
///
/// VERIFIED: the offset is `2 FIX(-s5 2^30)` phase words and each helper has amplitude `0.5`
/// (`tools/synth_wave_oracle.py --stage 0x12169D`, 320 of 320 words at random `s5`).
#[inline]
pub fn shape_saw(t: f32, dt: f32, i_sy: f32, s5: f32) -> f32 {
    let g = 0.5 * fade(2.0 * i_sy);
    g * (saw_diff(t, dt) + saw_diff(t - 0.5 * s5.clamp(0.0, 1.0), dt))
}

/// One sample of one Shape Square oscillator: two band-limited saws a pulse width apart.
/// `i_sy` is the increment in cycles per SY frame (fade and width law), `dt` the render increment.
#[inline]
pub fn square_wave(t: f32, dt: f32, i_sy: f32, shape: f32) -> f32 {
    square_wave_mod(t, dt, i_sy, shape, 0.0)
}

/// [`square_wave`] with the modulation word `s19`: only the base word `s17` is limited by the
/// room left at this pitch, `W = clip(clip(s17, room) + s19, 1)`.
///
/// VERIFIED: the width line of `tools/synth_stage_shapes.py` `square_offset` (bit exact, 160 of
/// 160 oracle words at random `s17`, `tools/synth_wave_oracle.py --stage 0x121AB5`).
#[inline]
pub fn square_wave_mod(t: f32, dt: f32, i_sy: f32, shape: f32, modulation: f32) -> f32 {
    let a = 2.0 * i_sy;
    let room = 1.0 - (a * SQUARE_FADE).min(1.0);
    let w = (shape.clamp(-room, room) + modulation).clamp(-1.0, 1.0);
    let g = SQUARE_AMP * fade(a);
    // `saw_diff` is minus the helper saw, so the firmware `-(saw(x) - saw(x - off))` is its difference
    g * (saw_diff(t + 0.5 * (1.0 - w), dt) - saw_diff(t, dt))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests_fw_stage_golden as gold;
    use super::super::super::tests_fw_stage_golden2 as gold2;
    use super::*;

    fn worst(got: impl Iterator<Item = (f32, f32)>) -> f32 {
        got.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }

    /// `(phase, increment, s5, four samples)` of stage `0x12169D`, one oscillator at weight 1,
    /// from `synth_wave_model.saw_helper` (the model checked by `tools/synth_wave_oracle.py`).
    const SHAPE_SAW: [(u32, u32, f32, [f32; 4]); 6] = [
        (
            0x0000_0000,
            0x0080_0000,
            0.0,
            [0.746_093_7, 0.992_187_5, 0.988_281_2, 0.984_375],
        ),
        (
            0x7F00_0000,
            0x0080_0000,
            0.5,
            [0.253_906_2, 0.25, 0.246_093_7, 0.242_187_5],
        ),
        (
            0x3FE0_0000,
            0x0200_0000,
            0.25,
            [0.610_351_6, 0.594_726_6, 0.579_101_6, 0.563_476_6],
        ),
        (
            0xC000_0000,
            0x0400_0000,
            1.0,
            [-0.031_25, -0.062_5, -0.093_75, -0.125],
        ),
        (
            0xFF80_0000,
            0x0100_0000,
            0.75,
            [0.089_843_7, 0.332_031_2, 0.355_468_7, 0.347_656_2],
        ),
        (
            0x1000_0000,
            0x1000_0000,
            0.625,
            [0.062_5, -0.062_5, -0.062_5, 0.187_5],
        ),
    ];

    #[test]
    fn shape_saw_matches_the_python_model() {
        const TURN: f64 = 4_294_967_296.0;
        let w = worst(SHAPE_SAW.iter().flat_map(|&(phase, inc, s5, want)| {
            let dt = (f64::from(inc) / TURN) as f32;
            (1..=4u32).zip(want).map(move |(k, y)| {
                let p = f64::from(phase.wrapping_add(inc.wrapping_mul(k))) / TURN;
                (shape_saw(p as f32, dt, dt, s5), y)
            })
        }));
        assert!(w < 2e-5, "worst deviation {w}");
    }

    #[test]
    fn saw_matches_the_python_model_golden_grid() {
        let w = worst((0..gold::SAW_OUT.len()).map(|i| {
            let (p, dt) = (
                f32::from_bits(gold::SAW_PHASE[i]),
                f32::from_bits(gold::SAW_DT[i]),
            );
            (saw_diff(p, dt), f32::from_bits(gold::SAW_OUT[i]))
        }));
        assert!(w < 1e-6, "worst deviation {w}");
    }

    #[test]
    fn noise_matches_the_python_model_bit_for_bit() {
        let mut s = NOISE_SEED;
        for i in 0..gold::NOISE_OUT.len() {
            s = noise_step(s);
            assert_eq!(s, gold::NOISE_STATE[i], "state {i}");
            assert_eq!(noise_sample(s).to_bits(), gold::NOISE_OUT[i], "sample {i}");
        }
    }

    #[test]
    fn spread_law_matches_the_python_model() {
        let w = worst((0..gold::SPREAD_IN.len()).map(|i| {
            (
                spread_u(f32::from_bits(gold::SPREAD_IN[i])),
                f32::from_bits(gold::SPREAD_OUT[i]),
            )
        }));
        assert!(w < 1e-6, "worst deviation {w}");
    }

    #[test]
    fn shape_square_matches_the_python_model_golden_grid() {
        let w = worst((0..gold2::SQUARE_OUT.len()).map(|i| {
            let (p, dt) = (
                f32::from_bits(gold2::SQUARE_PHASE[i]),
                f32::from_bits(gold2::SQUARE_DT[i]),
            );
            let got = square_wave(p, dt, dt, f32::from_bits(gold2::SQUARE_SHAPE[i]));
            (got, f32::from_bits(gold2::SQUARE_OUT[i]))
        }));
        assert!(w < 1e-6, "worst deviation {w}");
    }
    /// Width words of `tools/synth_stage_shapes.py` `square_offset` (bit exact against the
    /// oracle): `(increment word, s17, s19, W)`, the room clipping `s17` only.
    #[test]
    fn square_width_takes_the_modulation_after_the_room_limit() {
        for (inc, s17, s19, w) in [
            (0x0800_0000u32, 0.9f32, 0.0f32, 0.65625f32),
            (0x0800_0000, 0.9, 0.4, 1.0),
            (0x1000_0000, 0.2, 0.9, 1.0),
            (0x0800_0000, -0.9, -0.2, -0.85625),
        ] {
            let i_sy = inc as f32 / 4_294_967_296.0;
            let g = SQUARE_AMP * fade(2.0 * i_sy);
            for t in [0.1f32, 0.3, 0.55, 0.8] {
                let want = g * (saw_diff(t + 0.5 * (1.0 - w), i_sy) - saw_diff(t, i_sy));
                let got = square_wave_mod(t, i_sy, i_sy, s17, s19);
                assert!((got - want).abs() < 1e-5, "{s17} {s19} {t}: {got} {want}");
            }
        }
    }
    #[test]
    fn multi_voice_octaves_equal_the_image_words() {
        use crate::dsp_image::synth_words as fw;
        fw::with_core(fw::ORG_CORE2, |m| {
            for (i, want) in MULTI_OCTAVES.iter().enumerate() {
                assert_eq!(m.dm(0xC1596 + i as u32), want.to_bits(), "voice {i}");
            }
        });
    }
}
