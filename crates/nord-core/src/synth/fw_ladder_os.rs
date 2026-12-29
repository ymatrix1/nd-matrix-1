//! `--synth-ladder-oversample` (D1731): the Ladder24 coefficients of a host below 48 kHz whose
//! cutoff comes near or passes its ceiling of `0.49 fs`.
//!
//! One ladder, one state. Over `(0.45..0.49) fs` each host sample is split into two sub-steps of
//! `1 - m/2` and `m/2` samples, with `m` going from 0 to 1: at 0 this is the single step, at 1
//! two half steps at `2 fs`. Each sub-step takes the words of its own rate `fs / length`, so the
//! section pole stays at the cutoff. Summing the outputs of two ladders instead cancels near the
//! cutoff, because their phases differ.

use super::fw_filter::{cutoff_to_r, TablePos, FW_CUTOFF_MAX_FRACTION};
use super::fw_ladder::{LadderCoefs, SubStep};

/// Width of the cutoff band (fraction of the host sample rate), ending at
/// [`FW_CUTOFF_MAX_FRACTION`], over which the second sub-step grows from nothing to half a sample.
///
/// ASSUMED: `0.04 fs` (1.76 kHz on a 44.1 kHz host). Chosen so that a 20 Hz cutoff move changes
/// the response by less than 0.5 dB (test `sweeping_the_cutoff_through_the_band_has_no_step`).
pub const FW_LADDER_OS_FADE_WIDTH: f32 = 0.04;

/// Splits below this are the single step.
///
/// ASSUMED: guard that keeps the rate of the second sub-step finite.
const SPLIT_MIN: f32 = 1e-4;

/// How far the sample is split for `cutoff_hz` on a host of `fs`, `0..1`.
fn split(cutoff_hz: f32, fs: f32) -> f32 {
    if !cutoff_hz.is_finite() || fs >= crate::fx::CANON_RATE_HZ {
        return 0.0;
    }
    let lo = (FW_CUTOFF_MAX_FRACTION - FW_LADDER_OS_FADE_WIDTH) * fs;
    ((cutoff_hz - lo) / (FW_LADDER_OS_FADE_WIDTH * fs)).clamp(0.0, 1.0)
}

/// Words of one sub-step of `length` host samples.
fn sub_step(cutoff_hz: f32, pos: TablePos, fs: f32, length: f32) -> LadderCoefs {
    let rate = fs / length;
    LadderCoefs::at_host_rate(cutoff_to_r(cutoff_hz, rate), pos, rate)
}

/// The words of one host sample: the first sub-step, and the second one when `split > 0`. Without
/// `oversample`, or below the band, or at 48 kHz and above, this is the single step, bit for bit.
pub(super) fn coefs(
    cutoff_hz: f32,
    pos: TablePos,
    fs: f32,
    oversample: bool,
) -> (LadderCoefs, SubStep) {
    let m = if oversample {
        split(cutoff_hz, fs)
    } else {
        0.0
    };
    if m < SPLIT_MIN {
        return (sub_step(cutoff_hz, pos, fs, 1.0), SubStep::default());
    }
    let first = sub_step(cutoff_hz, pos, fs, 1.0 - 0.5 * m);
    let second = sub_step(cutoff_hz, pos, fs, 0.5 * m);
    (
        LadderCoefs { split: m, ..first },
        SubStep {
            a: second.a,
            b: second.b,
            c: second.c,
            h2: second.h2,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::super::fw_ladder::FwLadder;
    use super::*;

    const FS: f32 = 44_100.0;

    /// Level in dB of a sine through the settled ladder.
    fn run(f: &mut FwLadder, x: f32, co: &(LadderCoefs, SubStep)) -> f32 {
        if co.0.split > 0.0 {
            f.process_split(x, &co.0, co.1)
        } else {
            f.process(x, &co.0)
        }
    }

    fn level(co: &(LadderCoefs, SubStep), tone: f32) -> f32 {
        let mut f = FwLadder::default();
        let (mut sum, n) = (0.0_f64, 4_410);
        for i in 0..3 * n {
            let w = std::f64::consts::TAU * f64::from(tone) / f64::from(FS);
            let y = run(&mut f, (0.05 * (w * i as f64).sin()) as f32, co);
            if i >= 2 * n {
                sum += f64::from(y) * f64::from(y);
            }
        }
        10.0 * (sum / n as f64).log10() as f32
    }

    #[test]
    fn outside_the_band_the_words_are_one_step_or_two_half_steps() {
        let pos = TablePos::from_resonance(0.5);
        let single = sub_step(19_000.0, pos, FS, 1.0);
        assert_eq!(coefs(19_000.0, pos, FS, true).0, single);
        assert_eq!(coefs(30_000.0, pos, FS, false).0.split, 0.0);
        assert_eq!(coefs(30_000.0, pos, 48_000.0, true).0.split, 0.0);
        let (first, second) = coefs(30_000.0, pos, FS, true);
        let half = sub_step(30_000.0, pos, 2.0 * FS, 1.0);
        assert_eq!(first, LadderCoefs { split: 1.0, ..half });
        assert_eq!((second.b, second.c, second.h2), (half.b, half.c, half.h2));
    }

    #[test]
    fn sweeping_the_cutoff_through_the_band_has_no_step() {
        for res in [0.0, 0.3, 0.5] {
            let pos = TablePos::from_resonance(res);
            for tone in [8_000.0, 12_000.0, 18_000.0, 20_500.0] {
                let mut last = level(&coefs(19_700.0, pos, FS, true), tone);
                let mut cut = 19_700.0;
                while cut < 21_800.0 {
                    cut += 20.0;
                    let now = level(&coefs(cut, pos, FS, true), tone);
                    assert!(
                        (now - last).abs() < 0.5,
                        "res {res} tone {tone} cutoff {cut}: {last:.2} -> {now:.2} dB"
                    );
                    last = now;
                }
            }
        }
    }

    /// Two ladders summed read 10 dB under both ends. The split ladder stays within 3 dB of the
    /// lower end (the worst is a 20.5 kHz tone, above the cutoff, just inside the band).
    #[test]
    fn the_band_has_no_notch_between_its_ends() {
        for res in [0.0, 0.3, 0.5] {
            let pos = TablePos::from_resonance(res);
            for tone in [8_000.0, 12_000.0, 18_000.0, 20_500.0] {
                let at = |cut| level(&coefs(cut, pos, FS, true), tone);
                let floor = at(19_845.0).min(at(21_609.0)) - 3.0;
                for i in 1..16 {
                    let cut = 19_845.0 + i as f32 * 110.25;
                    assert!(
                        at(cut) > floor,
                        "res {res} tone {tone} cutoff {cut}: {:.2} dB under {floor:.2}",
                        at(cut)
                    );
                }
            }
        }
    }

    #[test]
    fn the_state_does_not_replay_after_a_cutoff_jump() {
        let pos = TablePos::from_resonance(0.5);
        let mid = coefs(20_700.0, pos, FS, true);
        let top = coefs(22_000.0, pos, FS, true);
        let low = coefs(1_000.0, pos, FS, true);
        let mut f = FwLadder::default();
        for i in 0..4_410 {
            let x = 0.5 * (std::f32::consts::TAU * 8_000.0 * i as f32 / FS).sin();
            run(&mut f, x, if i < 2_205 { &top } else { &mid });
        }
        for _ in 0..2 * 44_100 {
            run(&mut f, 0.0, &low);
        }
        let peak = (0..200).fold(0.0_f32, |m, _| m.max(run(&mut f, 0.0, &top).abs()));
        assert!(peak < 1e-4, "{peak}");
    }
}
