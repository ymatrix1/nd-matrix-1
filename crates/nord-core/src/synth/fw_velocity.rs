//! Synth velocity laws of the ORG core 2 strip: amp velocity gain `V` and filter-envelope factor `F`.
//!
//! The ARM key message carries `g = key_velocity_g(vel)` (byte 1 = `0x80 + g`, [`super::key_velocity`])
//! in the controller word of the slot. The core 2 pass turns it into two gains (run of the real
//! pass with `sharc-org`, `tools/synth_velocity_law.py`, `docs/research/synth-velocity.md`):
//!
//! * Amp: `kAmpEnvVel` (setting `0..=3`) sends the pair `a = strip 0 word 53`, `b = strip 6 word 53`
//!   (`kAmpEnvVel`, `tools/arm_edit_knobs.py`); the slot word `DM(0xC10B4)` is
//!   `bits(V) = bits(a) + ((bits(a + b) - bits(a)) * G >> 7)`, i.e. a geometric blend from `a`
//!   (`-6 s` dB, `s` the setting) at `g = 0` to `a + b` (`+2 s` dB) at the top, `G = g` and `G = 128` for
//!   `g = 127`. Setting 0 is 1.0 for every velocity.
//! * Filter envelope: with `kFltEnvVel` on the peak of the filter envelope is scaled by
//!   `F = G / 128` (`DM(0xC2723)`), off it is 1.0.
//!
//! VERIFIED: every `V` and `F` word equals the oracle series of 768 rows within 1 float ulp
//! (`python tools/synth_velocity_law.py oracle` with the local ORG image reports the largest
//! difference; the series is not tracked, D128). The test `law_words_are_unchanged` pins the
//! model words that were compared.
//!
//! VERIFIED (real program recall, `tools/synth_velocity_apply.py`, synth-velocity section 8): `V`
//! is a linear gain on the voice after the filter (core 2 output words equal `V` times the output
//! with setting 0: every sample from key-on within 2.4e-7 of the peak, relative error within 1e-4
//! once the onset has passed), and `F` multiplies the filter envelope depth (cutoff coefficient
//! within 2e-4 of the run with `amount * F`).

/// VERIFIED: `kAmpEnvVel` strip 0 word 53 (`a`) for the settings `0..=3` (float32 bits), the table
/// in the ARM image (test `amp_words_equal_the_arm_tables`).
const AMP_A: [u32; 4] = [0x3F80_0000, 0x3F00_4DCE, 0x3E80_9BCC, 0x3E00_E9F9];
/// VERIFIED: `bits(a + b)` for the settings `0..=3`, `b` = strip 6 word 53 `0, 0x3F41FB22, 0x3FAAB6D5,
/// 0x3FEF4782` (derived by the float add; equals the oracle word at `G = 128`). The sums are the
/// ARM table next to `a` (test `amp_words_equal_the_arm_tables`).
const AMP_TOP: [u32; 4] = [0x3F80_0000, 0x3FA1_2478, 0x3FCA_DDC8, 0x3FFF_64C1];

/// `G`: the key byte `g = 127` acts as 128 (VERIFIED, oracle: the filter factor at `g = 127` in
/// `level_link_rows_equal_the_oracle_peak`).
#[inline]
pub fn effective_g(g: u8) -> u32 {
    if g >= 127 {
        128
    } else {
        u32::from(g)
    }
}

/// Amp velocity gain `V` of the setting `0..=3` (clamped) and key byte `g` (`0..=127`).
#[inline]
pub fn amp_gain(setting: u8, g: u8) -> f32 {
    let s = usize::from(setting.min(3));
    let a = AMP_A[s];
    let span = AMP_TOP[s] - a;
    f32::from_bits(a + ((span * effective_g(g)) >> 7))
}

/// ARM key byte `g` of a normalised velocity (`0..=1`, rounded to the MIDI velocity).
#[inline]
pub fn key_byte(velocity: f32) -> u8 {
    super::key_velocity::key_velocity_g(
        crate::exact_round::round(velocity.clamp(0.0, 1.0) * 127.0) as u8
    )
}

/// Filter-envelope velocity factor `F = G / 128`.
#[inline]
pub fn filter_factor(g: u8) -> f32 {
    effective_g(g) as f32 / 128.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn law_words_are_unchanged() {
        use super::super::tests_capture_digest::digest;
        let amp = (0..4u8).flat_map(|s| (0..128u8).map(move |g| amp_gain(s, g).to_bits()));
        let off = (0..128u8).map(|_| 1.0f32.to_bits());
        let on = (0..128u8).map(|g| filter_factor(g).to_bits());
        assert_eq!(digest(amp.chain(off).chain(on)), 0x2706_3C33_479B_3A93);
    }

    #[test]
    fn endpoints_are_the_dsp_pair_and_setting_zero_ignores_velocity() {
        for g in 0..=127u8 {
            assert_eq!(amp_gain(0, g), 1.0);
        }
        // g = 0: a = 10^(-0.3 s), top: 10^(0.1 s) (-6 s dB to +2 s dB).
        for s in 1..=3u8 {
            let lo = 10f32.powf(-0.3 * f32::from(s));
            let hi = 10f32.powf(0.1 * f32::from(s));
            assert!((amp_gain(s, 0) / lo - 1.0).abs() < 1e-3, "setting {s} low");
            assert!(
                (amp_gain(s, 127) / hi - 1.0).abs() < 1e-3,
                "setting {s} high"
            );
        }
        assert_eq!(filter_factor(0), 0.0);
        assert_eq!(filter_factor(64), 0.5);
        assert_eq!(filter_factor(127), 1.0);
    }

    #[test]
    fn gains_rise_monotonically_with_the_key_byte_and_the_setting_deepens_the_range() {
        for s in 1..=3u8 {
            for g in 1..=127u8 {
                assert!(amp_gain(s, g) >= amp_gain(s, g - 1), "setting {s} g{g}");
                assert!(filter_factor(g) >= filter_factor(g - 1));
            }
        }
        for g in [0u8, 32, 64] {
            assert!(amp_gain(3, g) < amp_gain(2, g) && amp_gain(2, g) < amp_gain(1, g));
        }
        assert!(amp_gain(3, 127) > amp_gain(2, 127) && amp_gain(2, 127) > amp_gain(1, 127));
        assert_eq!(amp_gain(9, 40), amp_gain(3, 40), "settings above 3 clamp");
    }

    #[test]
    fn amp_words_equal_the_arm_tables() {
        let Some(arm) = crate::synth::tests_fw_image_words::arm_code() else {
            return;
        };
        let word = |at: usize| u32::from_le_bytes(arm[at..at + 4].try_into().unwrap());
        // `a` for the settings 0..=3, then `a + b`, adjacent in `bank0_CODE`.
        let b: [u32; 4] = [0, 0x3F41_FB22, 0x3FAA_B6D5, 0x3FEF_4782];
        for s in 0..4 {
            assert_eq!(word(0x2F_A198 + 4 * s), AMP_A[s], "a {s}");
            assert_eq!(word(0x2F_A1A8 + 4 * s), AMP_TOP[s], "top {s}");
            let sum = f32::from_bits(AMP_A[s]) + f32::from_bits(b[s]);
            assert_eq!(sum.to_bits(), AMP_TOP[s], "a + b {s}");
        }
    }
}
