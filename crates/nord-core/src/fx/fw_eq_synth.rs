//! Context words of the synth unit's Amp EQ (opt-in, `FirmwareFx::eq_synth_words`).
//!
//! The synth Amp units run the 4-frame routine with words designed for twice the frame rate
//! (`2 F = 86,804.69 Hz`, `docs/research/fx-eq-words.md` s8). The gain words are the piano's and the
//! same word laws hold (s9); the words that depend on the rate are derived here from the piano's,
//! so no second table is kept:
//!
//! * treble pole: the one-pole corner redesigned at `2 F` (`t = (1 - p) / (1 + p)` becomes
//!   `t / (1 + sqrt(1 + t^2))`, the tangent of half the angle);
//! * bass smoother: `1 - sqrt(1 - a)`, half the step of time per frame;
//! * mid `B`, `C`: the two poles mapped by `s -> s / 2` of the bilinear transform,
//!   `z' = (3 z + 1) / (z + 3)`.
//!
//! EMPIRICAL: the derivations are inferred, not decoded; checked against the captured synth words
//! of `docs/research/data/fx-param-fits.csv` (tests below): pole and smoother within `3e-4`, mid
//! `B`, `C` within 1.2 % up to frequency index 63 and 8.5 % at 127. Response against the synth
//! words: within 0.75 dB up to index 95, 2.4 dB at 127 (`python tools/fx_tone_rows.py synth`, `fx-eq-words.md` s10).

use super::fw_eq_words::{
    at_offsets, bass_smoother_of, freq_words, mid_law, shelf_gain, shelf_pole_of, TargetWords,
};
use super::fw_map::{tone_bass_smoother, tone_shelf_pole};

/// The treble pole word (`-p`) of count 0 for twice the rate.
fn double_rate_pole(e: f32) -> f32 {
    let p = -f64::from(e);
    let t = (1.0 - p) / (1.0 + p);
    let half = t / (1.0 + (1.0 + t * t).sqrt());
    (-(1.0 - half) / (1.0 + half)) as f32
}

/// The bass smoother word of count 0 for twice the rate.
fn double_rate_smoother(a: f32) -> f32 {
    (1.0 - (1.0 - f64::from(a)).sqrt()) as f32
}

/// Mid words `(B, C)` for twice the rate. The stage's poles have product `D = 1 - B C` and sum
/// `T = 2 - B C - B^2`; both are mapped by `z' = (3 z + 1) / (z + 3)`.
fn double_rate_mid(b: f32, c: f32) -> (f32, f32) {
    let (b, c) = (f64::from(b), f64::from(c));
    let (d, t) = (1.0 - b * c, 2.0 - b * c - b * b);
    let den = d + 3.0 * t + 9.0;
    let d2 = (9.0 * d + 3.0 * t + 1.0) / den;
    let t2 = (6.0 * d + 10.0 * t + 6.0) / den;
    let b2 = (1.0 + d2 - t2).sqrt();
    (b2 as f32, ((1.0 - d2) / b2) as f32)
}

/// The synth unit's `(offset, word)` target pairs of one setting.
pub(super) fn target_words(bass: f32, mid: f32, treble: f32, freq: f32) -> TargetWords {
    let (bf, cf) = freq_words(freq);
    let (bf, cf) = double_rate_mid(bf, cf);
    let (b, c, d) = mid_law(bf, cf, mid);
    at_offsets(
        shelf_gain(bass),
        b,
        c,
        d,
        shelf_pole_of(double_rate_pole(tone_shelf_pole(0.0)), treble),
        shelf_gain(treble),
        bass_smoother_of(double_rate_smoother(tone_bass_smoother(0.0)), bass),
    )
}

#[cfg(test)]
mod tests {
    use super::super::fw_eq::FwEqStage;
    use super::*;

    const FITS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/research/data/fx-param-fits.csv"
    ));

    /// Captured `(knob value, word)` samples of the synth unit's `id` at context offset `ctx`.
    fn captured(id: &str, ctx: i32) -> Vec<(f32, f32)> {
        let row = FITS
            .lines()
            .filter(|l| l.starts_with("Amp,1,") && l.contains("0xc04438d8"))
            .filter(|l| l.contains(id) && l.contains(&format!(",{ctx},")))
            .find(|l| l.rsplit(',').next().is_some_and(|k| k.contains("synth")))
            .expect("synth row");
        row.split(',')
            .find(|f| f.contains(';'))
            .expect("samples")
            .split(';')
            .map(|s| {
                let (k, w) = s.split_once(':').expect("sample");
                let w = u32::from_str_radix(&w[2..], 16).expect("hex");
                (k.parse().expect("knob"), f32::from_bits(w))
            })
            .collect()
    }

    fn word(words: TargetWords, off: i32) -> f32 {
        words.iter().find(|w| w.0 == off).expect("offset").1
    }

    #[test]
    fn pole_smoother_and_gain_words_are_the_captured_synth_words() {
        for (v, want) in captured("kAmpTreble", -28) {
            let got = word(target_words(0.0, 0.0, v, 64.0), -0x1C);
            assert!((got - want).abs() < 4e-4, "E at {v}: {got} {want}");
        }
        for (v, want) in captured("kAmpBass", -20) {
            let got = word(target_words(v, 0.0, 0.0, 64.0), -0x14);
            assert!((got - want).abs() < 3e-5, "a at {v}: {got} {want}");
        }
    }

    #[test]
    fn mid_words_are_near_the_captured_synth_words() {
        for (ctx, off) in [(-31, -0x1F), (-23, -0x17)] {
            for (v, want) in captured("kAmpMidFreq", ctx) {
                let got = word(target_words(0.0, 0.0, 0.0, v), off);
                let tolerance = if v <= 63.0 { 0.012 } else { 0.086 };
                assert!(
                    (got / want - 1.0).abs() < tolerance,
                    "{ctx} at {v}: {got} {want}"
                );
            }
        }
        // the gain series, at the default frequency
        for (ctx, off) in [(-31, -0x1F), (-23, -0x17), (-24, -0x18)] {
            for (v, want) in captured("kAmpMid", ctx) {
                let got = word(target_words(0.0, v, 0.0, 64.0), off);
                let near = (got - want).abs() < 0.012 * want.abs() + 1e-3;
                assert!(near, "{ctx} at {v}: {got} {want}");
            }
        }
    }

    /// Gain of the stage in dB for a sine of `cycles` per engine frame.
    fn gain_db(stage: &mut FwEqStage, cycles: f64) -> f64 {
        let (mut s, mut c) = (0.0f64, 0.0f64);
        let n = 40_000;
        for k in 0..2 * n {
            let ph = std::f64::consts::TAU * cycles * f64::from(k);
            let y = f64::from(stage.process_frame([0.01 * ph.sin() as f32; 2])[0]);
            if k >= n {
                s += y * ph.sin();
                c += y * ph.cos();
            }
        }
        20.0 * (2.0 * (s * s + c * c).sqrt() / f64::from(n) / 0.01).log10()
    }

    /// The synth unit's response at `cycles` per engine frame: the 4-frame routine's recurrence
    /// with the captured words, evaluated at half that angle (the unit runs at twice the rate).
    fn unit_mid_db(b: f64, c: f64, d: f64, cycles: f64) -> f64 {
        let w = std::f64::consts::PI * cycles;
        // z = e^-jw, low = b z / (1 - z), band = b (1 + z) / 2 / (1 - z (1 - b c) + b low)
        let mul = |a: (f64, f64), x: (f64, f64)| (a.0 * x.0 - a.1 * x.1, a.0 * x.1 + a.1 * x.0);
        let div = |a: (f64, f64), x: (f64, f64)| {
            let n = x.0 * x.0 + x.1 * x.1;
            mul(a, (x.0 / n, -x.1 / n))
        };
        let z = (w.cos(), -w.sin());
        let low = div((b * z.0, b * z.1), (1.0 - z.0, -z.1));
        let den = (
            1.0 - z.0 * (1.0 - b * c) + b * low.0,
            -z.1 * (1.0 - b * c) + b * low.1,
        );
        let band = div((b * (1.0 + z.0) / 2.0, b * z.1 / 2.0), den);
        10.0 * ((1.0 + d * band.0).powi(2) + (d * band.1).powi(2)).log10()
    }

    #[test]
    fn the_stage_has_the_synth_units_response_where_the_piano_words_do_not() {
        let at = |ctx: i32, v: f32| {
            let c = captured("kAmpMid", ctx);
            f64::from(c.iter().find(|s| s.0 == v).expect("count").1)
        };
        let (b, c, d) = (at(-31, -60.0), at(-23, -60.0), at(-24, -60.0));
        let (mut synth_worst, mut piano_worst) = (0.0f64, 0.0f64);
        for hz in [200.0, 500.0, 800.0, 1000.0, 1500.0, 3000.0, 8000.0] {
            let cycles = hz / 43_402.343_75;
            let unit = unit_mid_db(b, c, d, cycles);
            let synth = gain_db(&mut FwEqStage::synth_unit(0.0, -60.0, 0.0, 64.0), cycles);
            let piano = gain_db(
                &mut FwEqStage::with_frames(4, 0.0, -60.0, 0.0, 64.0),
                cycles,
            );
            synth_worst = synth_worst.max((synth - unit).abs());
            piano_worst = piano_worst.max((piano - unit).abs());
        }
        assert!(synth_worst < 0.35, "{synth_worst}");
        assert!(piano_worst > 0.8, "{piano_worst}");
    }
}
