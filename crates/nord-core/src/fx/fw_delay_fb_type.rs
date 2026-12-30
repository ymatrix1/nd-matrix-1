//! What the delay feedback effect type (`kDlyFbFxType`) changes in the words of the delay itself:
//! the corners of the two `kDlyFbkFilt` all-passes and, under `FLAM`, the feedback of the left
//! line. Behind `FirmwareFx::delay_fb_type_words` (`--fx-delay-fb-type-words`, off by default;
//! `docs/research/fx-delay-fb-type-words.md`).

use super::DelayFeedbackFx;

/// Limits the effect puts on the corners of `kDlyFbkFilt`: the high-pass is the higher of the
/// filter's corner and `hp`, the low-pass the lower of the filter's corner and `lp`. Both are
/// `[at kDlyFbkAmt 0, at 127]`, in the Hz of the table of `fw_delay_fb::feedback_poles`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FilterLimits {
    pub hp: [f64; 2],
    pub lp: [f64; 2],
}

impl FilterLimits {
    /// Changes nothing.
    pub const NONE: Self = Self {
        hp: [0.0; 2],
        lp: [f64::INFINITY; 2],
    };

    /// The limits of an effect type. `Off`, `VIBE`, `FLAM` and `SPACE` without variation write
    /// the words of the plain delay.
    ///
    /// VERIFIED: all twelve `kDlyFbFxType` values, all four `kDlyFbkFilt` values and all 128
    /// `kDlyFbkAmt` values of the types with limits on a synth unit (five values otherwise), within
    /// 1.2e-7 (`tools/fx_delay_fb_type_words.py`,
    /// ARM harness, OS v1.66).
    ///
    /// Check: `the_effect_types_reproduce_the_captured_arm_words`.
    pub fn of(fx: DelayFeedbackFx, variation: bool) -> Self {
        let (hp, lp) = match (fx, variation) {
            (DelayFeedbackFx::Ensemble, _) => ([15.0, 15.0], [3750.0, 3750.0]),
            (DelayFeedbackFx::Chorus, false) => ([15.0, 15.0], [2500.0, 2500.0]),
            (DelayFeedbackFx::Chorus, true) => ([15.0, 62.5], [2500.0, 2500.0]),
            (DelayFeedbackFx::Space, true) => ([0.0, 0.0], [4000.0, 5000.0]),
            _ => return Self::NONE,
        };
        Self { hp, lp }
    }
}

/// `FLAM` offset in milliseconds (variation: twice as long), as the exponent of the left line's
/// feedback counts it: 1,797 and 3,594 frames at the ARM's 43,402.34 Hz.
const FLAM_MS: [f64; 2] = [1797.0 / 43.402_339, 3594.0 / 43.402_339];

/// Feedback gain of the left line under `FLAM`: `fb^(1 + D / T)` for delay time `T`, so the
/// left channel, which the stage behind the delay makes `D` later, decays as fast in time as the
/// right one. The right line keeps `fb`; the ping-pong matrix keeps its words.
///
/// VERIFIED: context word `c[-0x1A]` against `c[-0x19]` on synth, piano and organ units, delay
/// times 20, 250 and 1500 ms (`tools/fx_delay_fb_type_words.py`, OS v1.66).
///
/// Check: `flam_raises_the_left_feedback_to_the_captured_power`.
pub(super) fn flam_left_feedback(fb: f32, delay_ms: f32, variation: bool) -> f32 {
    let d = FLAM_MS[usize::from(variation)];
    fb.powf(1.0 + (d / f64::from(delay_ms.max(1.0))) as f32)
}

#[cfg(test)]
mod tests {
    use super::super::fw_delay_fb::feedback_poles_within;
    use super::super::{DelayFilterMode as M, LayerFxChain};
    use super::*;
    use DelayFeedbackFx as F;

    /// Words the ARM wrote on a synth unit at 43,402.34 Hz, bit patterns `(a1, a2)`.
    #[rustfmt::skip]
    const CAPTURED: [(F, bool, M, u32, u32, u32); 3] = [
        (F::Ensemble, false, M::Off, 0, 0x3f7f_71d8, 0xbf10_87c7),
        (F::Chorus, false, M::Off, 64, 0x3f7f_71d8, 0xbf30_d020),
        (F::Off, false, M::Off, 64, 0x3f7f_d094, 0xbe7d_5525),
    ];

    #[test]
    fn the_effect_types_reproduce_the_captured_arm_words() {
        for (fx, var, mode, fb, a1, a2) in CAPTURED {
            let limits = FilterLimits::of(fx, var);
            let (g1, g2) = feedback_poles_within(limits, mode, fb as f32 / 127.0, 43_402.34);
            for (got, want) in [(g1, a1), (g2, a2)] {
                assert!(got.to_bits().abs_diff(want) <= 2, "{fx:?} {mode:?} {got}");
            }
        }
    }

    #[test]
    fn a_limit_takes_the_narrower_corner_of_the_two() {
        let fs = 43_402.34;
        let at = |fx, var, mode| feedback_poles_within(FilterLimits::of(fx, var), mode, 1.0, fs);
        // High-pass keeps its own high-pass corner and takes the effect's low-pass.
        assert_eq!(at(F::Chorus, false, M::Hp).0, at(F::Off, false, M::Hp).0);
        assert_eq!(
            at(F::Chorus, false, M::Hp).1,
            at(F::Chorus, false, M::Off).1
        );
        // Band-pass keeps its low-pass; the CHOR variation lifts its high-pass at full feedback.
        assert_eq!(at(F::Chorus, true, M::Bp).1, at(F::Off, false, M::Bp).1);
        assert!(at(F::Chorus, true, M::Bp).0 < at(F::Off, false, M::Bp).0);
        for fx in [F::Off, F::Vibe, F::Flam, F::Space] {
            assert_eq!(FilterLimits::of(fx, false), FilterLimits::NONE);
        }
    }

    #[test]
    fn flam_raises_the_left_feedback_to_the_captured_power() {
        // `kDlyFbkAmt` 64 at the boot time of 250 ms, and the variation
        let fb = 64.0 / 127.0;
        assert!((flam_left_feedback(fb, 250.0, false) - 0.449_867_6).abs() < 2e-5);
        assert!((flam_left_feedback(fb, 250.0, true) - 0.401_603_5).abs() < 2e-5);
        assert!((flam_left_feedback(1.0, 250.0, false) - 1.0).abs() < 1e-6);
        assert_eq!(flam_left_feedback(0.0, 250.0, false), 0.0);
    }

    fn render(flag: bool, fx: F, variation: bool, ping_pong: bool) -> Vec<[f32; 2]> {
        let fs = 48_000.0;
        let mut c = LayerFxChain::new(fs);
        c.delay_enabled = true;
        c.delay_time_ms = 30.0;
        c.delay_feedback = 0.6;
        c.delay_mix = 0.6;
        c.delay_fx = fx;
        c.delay_fx_variation = variation;
        c.delay_ping_pong = ping_pong;
        c.firmware_fx.delay_fb_type_words = flag;
        (0..12_000)
            .map(|i| {
                let x = if i < 200 {
                    (i as f32 * 1.3).sin() * 0.3
                } else {
                    0.0
                };
                c.process_delay(x, x, 120.0, 1.0 / fs)
            })
            .collect()
    }

    #[test]
    fn the_switch_changes_only_the_types_with_their_own_words() {
        for (fx, variation, changes) in [
            (F::Off, false, false),
            (F::Vibe, false, false),
            (F::Space, false, false),
            (F::Space, true, true),
            (F::Ensemble, false, true),
            (F::Chorus, false, true),
            (F::Flam, false, true),
        ] {
            let differs = render(true, fx, variation, false) != render(false, fx, variation, false);
            assert_eq!(differs, changes, "{fx:?} {variation}");
        }
        assert!(!LayerFxChain::new(48_000.0).firmware_fx.delay_fb_type_words);
    }

    #[test]
    fn under_flam_only_the_left_line_and_not_the_ping_pong_matrix_loses_feedback() {
        let energy =
            |v: &[[f32; 2]], ch: usize| v[6_000..].iter().map(|f| f[ch] * f[ch]).sum::<f32>();
        let (off, on) = (
            render(false, F::Flam, false, false),
            render(true, F::Flam, false, false),
        );
        assert!(energy(&on, 0) < 0.8 * energy(&off, 0));
        assert_eq!(energy(&on, 1), energy(&off, 1));
        assert!(render(true, F::Flam, false, true) == render(false, F::Flam, false, true));
    }
}
