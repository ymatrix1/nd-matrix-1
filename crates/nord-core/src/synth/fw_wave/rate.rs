//! Runs the WAVE stage at its own rate and resamples it to the host rate.
//!
//! The stage holds each value for two samples and filters at the stage rate
//! ([`STAGE_PER_SY`] `x F_SY = 86,804.69 Hz`). Stepped once per host sample instead, the hold and
//! the biquads move with the host rate and fold sidebands into the audio band (at 48 kHz, about
//! 35 dB under the fundamental; the LLE voice record has none,
//! `docs/research/fm-wave-lle-compare.md`).

use super::{wave_stage_sample, Super24Tables, WaveBankState, WaveWords};

/// VERIFIED: stage samples per SY frame (4 per pass of 2 frames, `docs/research/fm-banks-1-2.md`
/// s1); the FM stream uses the same rate. Checked against the oracle-verified stage model by
/// `tools/tests/test_synth_stage_wave_rate.py`.
const STAGE_PER_SY: f32 = 2.0;
/// ASSUMED: bound on the stage samples per host sample (a host rate under about 11 kHz plays
/// flat), so a degenerate increment cannot stall the audio thread.
const MAX_STAGE_STEPS: f32 = 8.0;

/// One output sample (lanes x and y: left and right) at the host rate for the render increment `dt` (cycles per host sample) and
/// SY increment `i_sy` (cycles per SY frame). Linear interpolation between stage samples
/// (ASSUMED, as [`super::super::fw_fm::FmVoiceStream`]).
pub fn wave_bank_sample(
    st: &mut WaveBankState,
    t: &Super24Tables,
    w: &WaveWords,
    dt: f32,
    i_sy: f32,
) -> [f32; 2] {
    let stage_dt = i_sy / STAGE_PER_SY;
    let ratio = dt / stage_dt;
    let ratio = if ratio.is_finite() {
        ratio.clamp(0.0, MAX_STAGE_STEPS)
    } else {
        0.0
    };
    st.pos += ratio;
    while st.pos >= 1.0 {
        st.out = [st.out[1], wave_stage_sample(st, t, w, stage_dt, i_sy)];
        st.pos -= 1.0;
    }
    let [a, b] = st.out;
    [0, 1].map(|l| a[l] + (b[l] - a[l]) * st.pos)
}

#[cfg(test)]
mod tests {
    use super::super::super::fw_super2::tables;
    use super::super::super::fw_wave_words::WAVE_WORDS;
    use super::super::wave_stage_sample;
    use super::*;

    const F: f32 = 261.625_58;
    const F_SY: f32 = 43_402.344;

    fn render(rate: f32, n: usize) -> Vec<f32> {
        super::super::prepare_wave_bank();
        let mut st = WaveBankState::default();
        (0..n)
            .map(|_| wave_bank_sample(&mut st, tables(), &WAVE_WORDS[0], F / rate, F / F_SY)[0])
            .collect()
    }

    /// The host output is the stage run at its own rate, read at the host's sample positions.
    #[test]
    fn a_48_khz_host_reads_the_stage_at_its_own_rate() {
        let host = render(48_000.0, 2_000);
        let ratio = STAGE_PER_SY * F_SY / 48_000.0;
        let mut st = WaveBankState::default();
        let mut stage = vec![0.0f32; 2];
        while stage.len() < (2_000.0 * ratio) as usize + 4 {
            stage.push(
                wave_stage_sample(
                    &mut st,
                    tables(),
                    &WAVE_WORDS[0],
                    F / (STAGE_PER_SY * F_SY),
                    F / F_SY,
                )[0],
            );
        }
        for (n, got) in host.iter().enumerate() {
            let at = (n + 1) as f64 * f64::from(F / 48_000.0) / f64::from(F / F_SY / 2.0);
            let (i, frac) = (at as usize, (at - at.floor()) as f32);
            let want = stage[i] + (stage[i + 1] - stage[i]) * frac;
            assert!(
                (got - want).abs() < 2e-3,
                "sample {n}: {got} against {want}"
            );
        }
    }

    #[test]
    fn the_level_does_not_depend_on_the_host_rate() {
        let rms = |rate: f32| {
            let x = render(rate, rate as usize);
            (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
        };
        let native = rms(STAGE_PER_SY * F_SY);
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let db = 20.0 * (rms(rate) / native).log10();
            assert!(db.abs() < 0.3, "{rate}: {db} dB");
        }
    }

    #[test]
    fn a_degenerate_increment_is_bounded_and_finite() {
        let mut st = WaveBankState::default();
        for (dt, i_sy) in [(0.49, 0.0), (f32::NAN, 0.01), (0.49, 1e-12)] {
            let y = wave_bank_sample(&mut st, tables(), &WAVE_WORDS[0], dt, i_sy);
            assert!(y.iter().all(|v| v.is_finite()) && st.pos < 1.0);
        }
    }

    #[test]
    fn unison_splits_the_two_lanes_and_one_voice_does_not() {
        super::super::prepare_wave_bank();
        for (unison, same) in [(0, true), (1, false), (2, false), (3, false)] {
            let mut st = WaveBankState::default();
            let w = WaveWords::for_unison(unison);
            let differs = (0..4_000)
                .map(|_| wave_bank_sample(&mut st, tables(), w, F / 48_000.0, F / F_SY))
                .any(|[l, r]| (l - r).abs() > 1e-4);
            assert_eq!(differs, !same, "unison {unison}");
        }
    }
}
