//! Coefficients of one key and velocity: the ARM table builder and the DSP note-on in one step.
//!
//! VERIFIED: the table law equals the ARM routine `0xC01BE108` word for word
//! (`tools/arm_swept_bank_law.py verify`), and the selection equals the PNO core 2 note-on
//! `0x120522` (`tools/sample_eq_lle.py verify`). This file is checked against both Python models
//! by `tests::the_law_matches_the_python_model` (a fixture of synthetic rows).

use super::tables::{SampleEqTables, STEPS};
use crate::cbin::SampleEqCurve;

/// Keys of the three curve points. VERIFIED: `tools/arm_swept_bank_law.py`.
const POINTS: [i32; 3] = [40, 64, 88];
/// Frequency axis of the bank: 65 Hz to 8 kHz. VERIFIED: `tools/arm_swept_bank_law.py verify`.
const F_LOW_HZ: f32 = 65.0;
const F_LOG_SPAN: f32 = 4.812_809_5;
/// Gain range of the gain table, dB. VERIFIED: `tools/arm_swept_bank_law.py verify`.
const GAIN_DB: f32 = 20.0;
/// Width byte to row set; any other value takes set 1. VERIFIED:
/// `tools/arm_swept_bank_law.py verify`.
const fn row_set(width: u8) -> usize {
    match width {
        1 => 0,
        2 => 2,
        _ => 1,
    }
}

/// What the note-on stores in the voice: `(g - 1) K`, `q` and `f`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Coefficients {
    pub band_gain: f32,
    pub damping: f32,
    pub freq: f32,
}

/// The DSP's 16 bit float: sign, 4 exponent bits, 11 mantissa bits, round trip of `x`.
///
/// VERIFIED: `tools/sample_eq_lle.py` (`unpack_short` of `short_float`).
fn short(x: f32) -> f32 {
    let w = x.to_bits();
    let exponent = ((w >> 23).wrapping_sub(8)) & 0xF;
    f32::from_bits((w & 0x8000_0000) | ((exponent + 120) << 23) | (w & 0x007F_F000))
}

fn lerp_row(row: &[f32; STEPS], x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) * (STEPS - 1) as f32;
    let i = (x as usize).min(STEPS - 2);
    (row[i + 1] - row[i]) * (x - i as f32) + row[i]
}

/// Entry `j` of the ARM gain table: `10^(dB / 20)` over `-20..20` dB (equal to the table within
/// 6.4e-8, `fx-swept-bank-law.md`).
fn gain_entry(j: usize) -> f32 {
    let db = -GAIN_DB + 2.0 * GAIN_DB * j as f32 / (STEPS - 1) as f32;
    10.0f32.powf(db / 20.0)
}

fn linear_gain(db: f32) -> f32 {
    let x = ((db + GAIN_DB) / (2.0 * GAIN_DB)).clamp(0.0, 1.0) * (STEPS - 1) as f32;
    let i = (x as usize).min(STEPS - 2);
    let low = gain_entry(i);
    (gain_entry(i + 1) - low) * (x - i as f32) + low
}

/// Gain in dB at `step`: held outside the outer points, linear between.
fn gain_db(step: i32, tenths: [i32; 3]) -> f32 {
    let [low, mid, high] = tenths.map(|t| t as f32 / 10.0);
    if step < POINTS[0] {
        return low;
    }
    if step > POINTS[2] {
        return high;
    }
    let delta = if step < POINTS[1] {
        mid - low
    } else {
        high - mid
    };
    delta / (POINTS[1] - POINTS[0]) as f32 * (step - POINTS[1]) as f32 + mid
}

/// Bank position `0..1` of `step` on the log frequency axis (lines through the three points).
fn position(step: i32, freq_hz: [i32; 3]) -> f32 {
    let [low, mid, high] = freq_hz.map(|f| {
        if f > 0 {
            (f as f32 / F_LOW_HZ).ln() / F_LOG_SPAN
        } else {
            0.0
        }
    });
    let span = (POINTS[1] - POINTS[0]) as f32;
    let slope = if step < POINTS[1] {
        (mid - low) / span
    } else {
        (high - mid) / span
    };
    (step - POINTS[1]) as f32 * slope + mid
}

/// `zero + (full - zero) * weight` on the float **bit patterns**, `weight` in Q1.31.
///
/// VERIFIED: `tools/sample_eq_lle.py` (`blend`).
fn blend(zero: f32, full: f32, weight: u32) -> f32 {
    let (a, b) = (zero.to_bits(), full.to_bits());
    let ssf = |x: u32| ((i64::from(x as i32) * i64::from(weight)) >> 31) as u32;
    f32::from_bits(a.wrapping_sub(ssf(a)).wrapping_add(ssf(b)))
}

/// Velocity weight of the key byte `g` (`0..=127`) in Q1.31; `full` is the No Dyn word.
///
/// EMPIRICAL: `g / 128` with 127 as full scale reproduces the 8 positions measured in the running
/// DSP (`sample-style-chunk.md`, velocity 1 to 126), test `the_weight_reproduces_the_positions`.
pub(super) fn weight(g: u8, full: bool) -> u32 {
    if full || g >= 127 {
        0x7FFF_FFFF
    } else {
        u32::from(g) << 24
    }
}

/// Coefficients at table index `step` (`0..=127`), or `None` when the band changes nothing.
pub(super) fn coefficients(
    tables: &SampleEqTables,
    curve: &SampleEqCurve,
    step: i32,
    weight: u32,
) -> Option<Coefficients> {
    let zero = short(linear_gain(gain_db(step, curve.gain_zero)));
    let full = short(linear_gain(gain_db(step, curve.gain_full)));
    let gain = blend(zero, full, weight);
    let boost = usize::from(gain >= 1.0);
    let rows = &tables.rows[row_set(curve.width)];
    let x = position(step, curve.freq_hz);
    let band_gain = (gain - 1.0) * short(lerp_row(&rows[boost], x));
    let c = Coefficients {
        band_gain,
        damping: lerp_row(&rows[2 + boost], x),
        freq: lerp_row(&rows[4 + boost], x),
    };
    (!curve.is_flat() && band_gain != 0.0).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(zero: i32, full: i32) -> SampleEqCurve {
        SampleEqCurve {
            freq_hz: [1000; 3],
            gain_zero: [zero; 3],
            gain_full: [full; 3],
            width: 0,
        }
    }

    #[test]
    fn the_weight_reproduces_the_positions() {
        // velocity, key byte, position measured in the DSP with a floor of -64
        for (vel, position) in [(10, -62), (32, -56), (48, -47), (64, -32)]
            .into_iter()
            .chain([(80, -6), (96, 25), (112, 56), (120, 63)])
        {
            let g = crate::synth::key_velocity::key_velocity_g(vel);
            let w = f64::from(weight(g, false)) / f64::from(1u32 << 31);
            let got = (-64.0 + 128.0 * w).floor().min(63.0) as i32;
            assert_eq!(got, position, "velocity {vel}");
        }
        assert_eq!(weight(5, true), 0x7FFF_FFFF);
    }

    #[test]
    fn a_flat_curve_and_a_zero_blend_are_no_band() {
        let t = SampleEqTables::synthetic();
        assert_eq!(coefficients(&t, &curve(0, 0), 64, weight(100, false)), None);
        assert_eq!(coefficients(&t, &curve(0, 60), 64, weight(0, false)), None);
    }

    #[test]
    fn velocity_moves_from_the_zero_gain_to_the_full_gain() {
        let t = SampleEqTables::synthetic();
        let at = |g| coefficients(&t, &curve(-120, 120), 64, weight(g, false)).unwrap();
        assert!(at(0).band_gain < 0.0 && at(127).band_gain > 0.0);
        // full velocity: +12 dB on the boost row
        let full = at(127);
        assert!(full.band_gain > 1.0 && full.freq > 0.0 && full.damping > 0.0);
    }

    #[test]
    fn the_curve_is_held_outside_keys_40_and_88() {
        let c = [-100, 0, 80];
        assert_eq!(gain_db(10, c), -10.0);
        assert_eq!(gain_db(127, c), 8.0);
        assert_eq!(gain_db(52, c), -5.0);
        assert_eq!(gain_db(76, c), 4.0);
    }

    #[test]
    fn the_short_float_keeps_eleven_mantissa_bits() {
        for x in [0.1f32, 0.68, 1.0, 1.9496, 3.767, 10.0] {
            assert!((short(x) - x).abs() <= x / 2048.0, "{x}");
        }
        assert_eq!(short(1.0), 1.0);
    }

    /// Local data only (`NS4_WAVE_TABLES`): the words the DSP holds (`0xE06EB..0xE06EF` of PNO
    /// core 2) for the factory sample "Brass Section Pop 3" (3 kHz, -8 to +6 dB, width 1) at key
    /// 60, measured with `lle_engine_run --sample-sty` (`fx-swept-bank-eq.md` s5).
    #[test]
    fn the_coefficients_equal_the_words_of_the_running_dsp() {
        let Ok(Some(t)) = super::super::tables::from_env() else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let c = SampleEqCurve {
            freq_hz: [3000; 3],
            gain_zero: [-80; 3],
            gain_full: [60; 3],
            width: 1,
        };
        for (g, freq, neg_q, band) in [
            (98, 0x3ed4_b5ab_u32, 0xbeaa_db53_u32, 0x3e12_cf67_u32),
            (12, 0x3ea6_35c6, 0xbfba_e230, 0xbf4b_b7cf),
        ] {
            let got = coefficients(&t, &c, 63, weight(g, false)).unwrap();
            for (name, a, b) in [
                ("f", got.freq, freq),
                ("q", -got.damping, neg_q),
                ("band", got.band_gain, band),
            ] {
                let b = f32::from_bits(b);
                assert!((a - b).abs() <= b.abs() * 2e-5, "g {g} {name}: {a} {b}");
            }
        }
    }

    /// Local data only: "Muted Brass Legato" (3.5 / 4 / 4.5 kHz, 0 to +6 dB) at keys 48, 60 and
    /// 72, velocity byte 98; the DSP used table entries 52, 64 and 76 (same run, s5).
    #[test]
    fn a_curve_that_moves_with_the_key_equals_the_dsp_words() {
        let Ok(Some(t)) = super::super::tables::from_env() else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let c = SampleEqCurve {
            freq_hz: [3500, 4000, 4500],
            gain_zero: [0; 3],
            gain_full: [60; 3],
            width: 0,
        };
        for (step, freq, neg_q, band) in [
            (52, 0x3efa_0e12_u32, 0xbf21_f213_u32, 0x3eec_47b3_u32),
            (64, 0x3f04_9b0d, 0xbf21_3296, 0x3eea_16f3),
            (76, 0x3f0b_970b, 0xbf20_86c2, 0x3ee8_16f6),
        ] {
            let got = coefficients(&t, &c, step, weight(98, false)).unwrap();
            for (a, b) in [
                (got.freq, freq),
                (-got.damping, neg_q),
                (got.band_gain, band),
            ] {
                let b = f32::from_bits(b);
                assert!((a - b).abs() <= b.abs() * 2e-5, "step {step}: {a} {b}");
            }
        }
    }

    #[test]
    fn the_law_matches_the_python_model() {
        // `tools/tests/test_sample_eq_port.py` computes the same numbers from
        // `arm_swept_bank_law.build` and `sample_eq_lle.select` over these synthetic rows.
        let t = SampleEqTables::synthetic();
        let c = SampleEqCurve {
            freq_hz: [600, 900, 1200],
            gain_zero: [-30, -30, -30],
            gain_full: [60, 40, 20],
            width: 1,
        };
        let got = coefficients(&t, &c, 52, weight(98, false)).unwrap();
        let want = PYTHON;
        for (a, b) in [got.band_gain, got.damping, got.freq].into_iter().zip(want) {
            assert!((a - b).abs() <= b.abs() * 2e-6, "{a} {b}");
        }
    }

    /// `(g - 1) K`, `q`, `f` from the Python models (see the test above).
    const PYTHON: [f32; 3] = [0.206_321_6, 0.449_607_9, 0.136_968_15];
}
