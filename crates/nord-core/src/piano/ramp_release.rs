//! The timed-ramp release (`.npno` release type 1) without Soft Release, part of the
//! `--firmware-piano-release-time` opt-in.
//!
//! At the key release the ARM reads the voice's gain `L` back from the sample DSP and writes the
//! step `-L / n` into the slew record (`F11`, with `F14 = 1`, `F12 = 0`, `F16 = 1`), so the gain
//! falls linearly to zero in `n` updates (`0xC00B61AC`). `n` comes from the per-key release code.
//! `docs/research/piano-ramp-release.md`.

/// SMP updates per second of one voice record (one per two DSP frames; ASSUMED, as in
/// `piano-release-time.md`).
const UPDATE_HZ: f32 = 43_402.34 / 2.0;

/// Last entry of the ARM time table.
const CODE_MAX: u8 = 100;

/// The ramp time of release `code` in microseconds.
///
/// VERIFIED: `1000 * 10^(code / 20)` rounded to 100 us equals the 101 words of the ARM table at
/// `0xC0283C48` (OS v1.66; checked by `tools/arm_piano_ramp_release.py`, which stores no word).
pub fn ramp_time_us(code: u8) -> u32 {
    let exact = 1000.0 * 10f64.powf(f64::from(code.min(CODE_MAX)) / 20.0);
    (exact / 100.0).round() as u32 * 100
}

/// The number of updates `n` of the ramp of `code`.
///
/// VERIFIED (listing `0xC00B6350..0xC00B6378` and runs): `(t / 100 * 2205) / 1000`, both
/// divisions truncated; the written `F11` equals `-(L // n)` in Q23 on 9 runs of 3 sounds.
/// Checked by `tests::times_and_update_counts_equal_the_arm`.
pub fn ramp_updates(code: u8) -> u32 {
    let samples = u64::from(ramp_time_us(code) / 100) * 2205;
    (samples / 1000).max(1) as u32
}

/// The ramp time of `code` in seconds.
pub fn ramp_seconds(code: u8) -> f32 {
    ramp_updates(code) as f32 / UPDATE_HZ
}

/// The gain step per host sample of a voice released at gain `env` that reaches zero after
/// `seconds`.
pub(super) fn step_per_sample(env: f32, seconds: f32, sample_rate: f32) -> f32 {
    env / (seconds * sample_rate).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_update_counts_equal_the_arm() {
        // (code, table time in us, n read off the written step) of the runs.
        for (code, us, n) in [
            (20, 10_000, 220),
            (23, 14_100, 310),
            (28, 25_100, 553),
            (32, 39_800, 877),
            (35, 56_200, 1_239),
        ] {
            assert_eq!(ramp_time_us(code), us, "code {code}");
            assert_eq!(ramp_updates(code), n, "code {code}");
        }
        assert_eq!(ramp_time_us(0), 1_000);
        assert_eq!(ramp_time_us(255), 100_000_000);
    }

    #[test]
    fn the_step_empties_the_voice_in_the_ramp_time() {
        let step = step_per_sample(0.5, 0.010, 48_000.0);
        assert!((step * 480.0 - 0.5).abs() < 1e-6);
        assert!((ramp_seconds(23) - 310.0 / 21_701.17).abs() < 1e-7);
    }

    /// Every word of the ARM time table at `0xC0283C48`. Returns early without the v1.66 update
    /// file.
    #[test]
    fn times_equal_the_image_table() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        for (c, us) in code
            .words(0xC028_3C48, usize::from(CODE_MAX) + 1)
            .into_iter()
            .enumerate()
        {
            assert_eq!(ramp_time_us(c as u8), us, "code {c}");
        }
    }
}
