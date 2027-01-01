//! Firmware Ladder24 filter (Core2 stage `0x12549D`, `kFltType = 2`) as an opt-in filter.
//!
//! Spec: `docs/specs/synth-engine.md` section 4.1; evidence
//! `docs/research/synth-stage-models-9.md`; bit-exact model `tools/synth_filter_ladder.py`
//! (1840 of 1840 oracle words over 40 trials); goldens `tests_fw_ladder_golden.rs`.
//!
//! Four identical one-pole sections in cascade (`n(j+1) = (a o(j) + b n(j)) - c o(j+1)`, DC gain
//! one) with a global feedback: the output goes through the soft clip table `T`, a DC blocker
//! (`h0 s0 + h1 t - h2 s2`) and is subtracted from the input. The stage computes the four
//! coefficient words of the **next** call from the cutoff position `p` (the strip cutoff word
//! `R`, a float `0..1`) and the resonance word `q`:
//!
//! ```text
//! b = row0(p)   a = row1(p)   c = row2(p)   kf = row4(p) * q / 4       q = (idx + fr) / 128
//! ```

use super::fw_filter::TablePos;
use super::fw_ladder_tables::{ROW0, ROW1, ROW2, ROW4, SHAPER};
use crate::fx::CANON_RATE_HZ;

/// VERIFIED: image words `DM(0xC28F6 / 0xC28F4 / 0xC28F8)` (`h0 = -h1`, `h1`, `h2` of the DC blocker),
/// the operands of the listing `0x24A98C..0x24A9C0`, checked by the oracle (words equal) and
/// against the image by `ladder_words_and_rows_equal_the_org_image`.
const H1: f32 = 0.999_457_4;
const H2: f32 = -0.998_914_84;
/// VERIFIED: `DM(0xC28DA) = 0.25`, the scale of the resonance in `kf` (test
/// `ladder_words_and_rows_equal_the_org_image`).
const KF_SCALE: f32 = 0.25;

/// Coefficients of one call (the words `-18, -16, -14, -12` of the frame).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LadderCoefs {
    /// Section input weight `b` (row 0).
    pub b: f32,
    /// Section previous-input weight `a` (row 1).
    pub a: f32,
    /// Section pole term `c` (row 2, negative: the pole is `-c`).
    pub c: f32,
    /// Feedback gain `kf` in front of the shaper.
    pub kf: f32,
    /// DC blocker of the feedback path, `h1 = -h0` (the image word; rescaled off 48 kHz).
    pub h1: f32,
    /// DC blocker pole term `h2` (negative: the pole is `-h2`).
    pub h2: f32,
    /// `0` is one step per host sample. Above it the sample is two sub-steps on a host below
    /// 48 kHz (D1731, `fw_ladder_os.rs`), `1` being two halves; the words above are then those
    /// of the first one.
    pub split: f32,
}

/// The rate dependent words of the second sub-step (`h1 = (1 - h2) / 2`; `kf` is the first's).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SubStep {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub h2: f32,
}

#[inline]
fn lerp_row(row: &[u32; 129], idx: usize, fr: f32) -> f32 {
    let lo = f32::from_bits(row[idx]);
    let hi = f32::from_bits(row[idx + 1]);
    lo * (1.0 - fr) + hi * fr
}

impl LadderCoefs {
    /// Coefficients for the cutoff position `p` and the resonance position `res`.
    ///
    /// VERIFIED: equal to `tools/synth_filter_ladder.py::coefficients` within float32 rounding
    /// (test `coefficient_words_match_the_model`). `p` is clamped to `0..0.99` (the firmware word
    /// is the strip cutoff `R`, below 1).
    #[inline]
    pub fn new(p: f32, res: TablePos) -> Self {
        let p = if p.is_finite() {
            p.clamp(0.0, 0.992)
        } else {
            0.0
        };
        let fixed = (f64::from(p) * 2_147_483_648.0).round_ties_even() as i64;
        let idx = ((fixed >> 24) & 0x7F) as usize;
        let fr = (fixed & 0xFF_FFFF) as f32 / 16_777_216.0;
        let q = (res.idx as f32 + res.fr) / 128.0;
        Self {
            b: lerp_row(&ROW0, idx, fr),
            a: lerp_row(&ROW1, idx, fr),
            c: lerp_row(&ROW2, idx, fr),
            kf: lerp_row(&ROW4, idx, fr) * (q * KF_SCALE),
            h1: H1,
            h2: H2,
            split: 0.0,
        }
    }

    /// [`Self::from_r`] on a host of `fs`, meaning the same as on a 48 kHz host (D1600). At
    /// 48 kHz it is `from_r` bit for bit. Elsewhere two things that are fixed per sample are kept
    /// in Hz: the DC blocker of the feedback path (8.3 Hz at 48 kHz; 16.6 Hz at 96 kHz without
    /// this) and the lowest pole of the table (`ROW2[0]`, 7.8 Hz at 48 kHz, 15.6 Hz at 96 kHz
    /// without this).
    #[inline]
    pub fn at_host_rate(r: f32, res: TablePos, fs: f32) -> Self {
        let mut co = Self::from_r(r, res);
        if fs == CANON_RATE_HZ {
            return co;
        }
        // per-sample pole `p` at 48 kHz has the same frequency as `p^step` at `fs`
        let step = f64::from(CANON_RATE_HZ) / f64::from(fs);
        let lowest = f64::from(-f32::from_bits(ROW2[0]));
        let floor = lowest.powf(step);
        let want = (-2.0 * f64::from(r.max(0.0)).atan()).exp();
        if want >= floor || want > lowest {
            // the table's zero and pole coincide there (`a == b`), unit gain at DC
            co.c = -(want.min(floor) as f32);
            co.a = (1.0 + co.c) * 0.5;
            co.b = co.a;
        }
        co.h2 = -(f64::from(-H2).powf(step) as f32);
        co.h1 = (1.0 - co.h2) * 0.5;
        co
    }

    /// Coefficients for the strip cutoff coefficient `r = tan(pi fc / fs)` of the other filter
    /// stages: the position `p` is chosen so that the section pole `-c` equals `exp(-2 pi fc / fs)`
    /// (`2 atan r` rad per sample), the one-pole frequency that is also the resonance peak of the
    /// four-section loop.
    ///
    /// ASSUMED: the host cutoff is the section pole frequency. The firmware side is now traced
    /// (the stage reads `R` of the strip word, [`Self::from_strip_r`], and the ARM knob law is
    /// type independent, `synth-stage-models-10.md` s1); what stays assumed is that the host
    /// cutoff taper equals the knob taper. The search inverts the 129 entry row 2 (monotone).
    #[inline]
    pub fn from_r(r: f32, res: TablePos) -> Self {
        let r = if r.is_finite() { r.max(0.0) } else { 0.0 };
        let target = -(-2.0 * r.atan()).exp();
        let (mut lo, mut hi) = (0usize, 128usize);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if f32::from_bits(ROW2[mid]) <= target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (c0, c1) = (f32::from_bits(ROW2[lo]), f32::from_bits(ROW2[lo + 1]));
        let fr = ((target - c0) / (c1 - c0)).clamp(0.0, 1.0);
        Self::new((lo as f32 + fr) / 128.0, res)
    }

    /// Coefficients for the strip table value `R` taken as the cutoff position, as the stage reads
    /// the frame word `DM(-30)` that the pass control block fills for every filter stage.
    ///
    /// VERIFIED (stage input): with the pass control block of the ORG image in place, strip word 3
    /// sweeps `R = 0.36083 .. 0.86` and the stage coefficients equal the rows at position `R`
    /// word for word (14 of 14 lane sets, `tools/synth_filter_ladder_strip.py`, test
    /// `strip_cases_match_the_stage`); the ARM sender of the cutoff words (`0xC01C56CC`) reads no
    /// filter type. Behind the ARM knob law (`i = knob - 52`,
    /// `docs/research/data/synth-filter-freq-law.csv`) the section pole frequency runs 74 Hz (knob
    /// 40), 149 Hz (52), 302 Hz (64), 2.5 kHz (100) to 7.8 kHz (117) at 48 kHz (test
    /// `pole_frequency_follows_the_knob_exponentially`): exponential in the knob, so the pole
    /// match of [`Self::from_r`] (host Hz = pole frequency) agrees with the firmware wherever the
    /// host taper is the knob taper. The voice chain keeps `from_r` because it is fed Hz, not the
    /// knob (ASSUMED).
    #[inline]
    pub fn from_strip_r(r: f32, res: TablePos) -> Self {
        Self::new(r, res)
    }

    /// Coefficients from the frame words (`w30` cutoff float word, `w28` resonance word).
    #[inline]
    pub fn from_words(w30: u32, w28: u32) -> Self {
        Self::new(f32::from_bits(w30), TablePos::from_word(w28))
    }
}

/// Soft clip `T(x)` of the feedback: linear interpolation of the 1025 word table at
/// `FIX(x, 31) >> 22` (input saturates at the 32-bit range).
#[inline]
fn shaper(x: f32) -> f32 {
    let p = (f64::from(x) * 2_147_483_648.0)
        .round_ties_even()
        .clamp(-2_147_483_648.0, 2_147_483_647.0) as i64;
    let i = (p >> 22) as i32;
    let fr = (p & 0x3F_FFFF) as f32 / 4_194_304.0;
    let lo = f32::from_bits(SHAPER[(i + 512) as usize]);
    let hi = f32::from_bits(SHAPER[(i + 513) as usize]);
    lo + (hi - lo) * fr
}

/// Flushes values too small to matter to zero so the states never become denormal.
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-24 {
        0.0
    } else {
        x
    }
}

/// State of one Ladder24 lane. `Copy`, no heap.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FwLadder {
    /// Section states (frame words `-10, -8, -6, -4`).
    sect: [f32; 4],
    /// Last output (`-2`), shaper output (`0`), feedback state (`2`).
    y: f32,
    t: f32,
    fb: f32,
}

impl FwLadder {
    /// Filters one sample. A non-finite input is treated as silence.
    #[inline]
    pub fn process(&mut self, x: f32, co: &LadderCoefs) -> f32 {
        self.step(x, co)
    }

    /// One sample as two sub-steps, `co` then `second` (D1731). The input is held over both and
    /// the second output is kept (ASSUMED converter shape).
    #[inline]
    pub fn process_split(&mut self, x: f32, co: &LadderCoefs, second: SubStep) -> f32 {
        self.step(x, co);
        let first_input = self.sect[0];
        let second = LadderCoefs {
            a: second.a,
            b: second.b,
            c: second.c,
            h1: (1.0 - second.h2) * 0.5,
            h2: second.h2,
            ..*co
        };
        let y = self.step(x, &second);
        // the stored previous input moves from the first sub-step to the second with `split`, so
        // a second sub-step of zero length leaves the single step behind
        if co.split < 1.0 {
            self.sect[0] = flush(first_input + (self.sect[0] - first_input) * co.split);
        }
        y
    }

    #[inline]
    fn step(&mut self, x: f32, co: &LadderCoefs) -> f32 {
        let x = if x.is_finite() { x } else { 0.0 };
        let t = shaper(co.kf * self.y);
        let fb = (-co.h1 * self.t + co.h1 * t) - co.h2 * self.fb;
        self.t = flush(t);
        self.fb = flush(fb);
        let u = x - fb;
        let old = [
            self.sect[0],
            self.sect[1],
            self.sect[2],
            self.sect[3],
            self.y,
        ];
        let mut n = u;
        let mut new = [u; 4];
        for j in 0..4 {
            n = (co.a * old[j] + co.b * new[j]) - co.c * old[j + 1];
            if j < 3 {
                new[j + 1] = n;
            }
        }
        for (s, v) in self.sect.iter_mut().zip(new) {
            *s = flush(v);
        }
        self.y = if n.is_finite() { flush(n) } else { 0.0 };
        self.y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dc_gain_is_one_without_feedback() {
        let co = LadderCoefs::new(0.3, TablePos { idx: 0, fr: 0.0 });
        assert_eq!(co.kf, 0.0);
        let mut f = FwLadder::default();
        let mut y = 0.0;
        for _ in 0..20_000 {
            y = f.process(0.5, &co);
        }
        assert!((y - 0.5).abs() < 2e-3, "dc {y}");
    }

    #[test]
    fn coefficients_follow_the_rows_and_the_resonance_scale() {
        let co = LadderCoefs::new(0.0, TablePos { idx: 64, fr: 0.0 });
        assert_eq!(co.b.to_bits(), ROW0[0]);
        assert_eq!(co.c.to_bits(), ROW2[0]);
        let want = f32::from_bits(ROW4[0]) * 0.5 * 0.25;
        assert!((co.kf - want).abs() < 1e-6);
        // the pole `-c` rises with the cutoff position
        let lo = LadderCoefs::new(0.1, TablePos { idx: 0, fr: 0.0 });
        let hi = LadderCoefs::new(0.8, TablePos { idx: 0, fr: 0.0 });
        assert!(-lo.c > -hi.c);
    }

    #[test]
    fn cutoff_coefficient_sets_the_section_pole() {
        let res = TablePos { idx: 0, fr: 0.0 };
        for fc_over_fs in [0.001f32, 0.01, 0.05, 0.15, 0.3] {
            let r = (std::f32::consts::PI * fc_over_fs).tan();
            let co = LadderCoefs::from_r(r, res);
            let want = (-std::f32::consts::TAU * fc_over_fs).exp();
            assert!(
                (-co.c - want).abs() < 2e-3 * want.max(0.05),
                "{fc_over_fs}: {} vs {want}",
                -co.c
            );
        }
        // outside the table the position saturates
        assert_eq!(LadderCoefs::from_r(1e-9, res).b.to_bits(), ROW0[0]);
        assert!(LadderCoefs::from_r(f32::NAN, res).b.is_finite());
    }

    #[test]
    fn strip_value_is_the_table_position() {
        let res = TablePos { idx: 0, fr: 0.0 };
        for r in [0.0f32, 0.36083, 0.5, 0.7, 0.9] {
            let (a, b) = (LadderCoefs::from_strip_r(r, res), LadderCoefs::new(r, res));
            assert_eq!(a.b.to_bits(), b.b.to_bits());
            assert_eq!(a.c.to_bits(), b.c.to_bits());
        }
        // the pole falls with the position and the range saturates at the top of the table
        let (lo, hi) = (
            LadderCoefs::from_strip_r(0.4, res),
            LadderCoefs::from_strip_r(0.9, res),
        );
        assert!(-lo.c > -hi.c);
        assert_eq!(
            LadderCoefs::from_strip_r(5.0, res).c.to_bits(),
            LadderCoefs::new(0.992, res).c.to_bits()
        );
        assert!(LadderCoefs::from_strip_r(f32::NAN, res).b.is_finite());
    }

    #[test]
    fn feedback_stays_bounded_and_guards_non_finite_input() {
        let co = LadderCoefs::new(0.5, TablePos { idx: 127, fr: 0.9 });
        let mut f = FwLadder::default();
        for n in 0..50_000 {
            let x = if n % 977 == 0 { 1.0 } else { 0.0 };
            let y = f.process(x, &co);
            assert!(y.is_finite() && y.abs() < 50.0, "{n}: {y}");
        }
        assert!(f.process(f32::NAN, &co).is_finite());
    }

    #[test]
    fn shaper_is_odd_linear_near_zero_and_saturates() {
        assert_eq!(shaper(0.0), 0.0);
        assert!((shaper(0.01) + shaper(-0.01)).abs() < 1e-7);
        assert!((shaper(0.001) - 6.0 * 0.001).abs() < 1e-3);
        assert!((shaper(1e9) - 0.6316).abs() < 1e-3);
        assert!((shaper(-1e9) + 0.6316).abs() < 1e-3);
    }

    /// Level of a sine through the loop, after it settled.
    fn tone_db(co: &LadderCoefs, hz: f32, fs: f32) -> f32 {
        let mut f = FwLadder::default();
        let n = fs as usize;
        let mut acc = 0.0f64;
        for k in 0..2 * n {
            let x = 0.1 * (std::f32::consts::TAU * hz * (k as f32 / fs)).sin();
            let y = f.process(x, co);
            if k >= n {
                acc += f64::from(y * y);
            }
        }
        10.0 * (acc / n as f64).log10() as f32
    }

    fn r_of(hz: f32, fs: f32) -> f32 {
        (std::f32::consts::PI * hz / fs).tan()
    }

    #[test]
    fn at_48_khz_the_host_rate_form_is_from_r() {
        let res = TablePos { idx: 100, fr: 0.3 };
        for r in [0.0, 1e-4, 9e-4, 0.01, 0.5, 30.0] {
            assert_eq!(
                LadderCoefs::at_host_rate(r, res, 48_000.0),
                LadderCoefs::from_r(r, res)
            );
        }
    }

    /// A resonant corner near the DC blocker, and one under the lowest table pole, sound the
    /// same at every host rate; `from_r` alone (the control) does not.
    #[test]
    fn a_low_resonant_corner_keeps_its_level_across_host_rates() {
        let res = TablePos::from_resonance(0.82);
        for (cut, tone) in [(29.0, 29.0), (14.1, 25.0)] {
            let at =
                |fs: f32| tone_db(&LadderCoefs::at_host_rate(r_of(cut, fs), res, fs), tone, fs);
            let native = at(48_000.0);
            for fs in [44_100.0, 96_000.0, 192_000.0] {
                assert!(
                    (at(fs) - native).abs() < 0.3,
                    "{cut} {fs}: {} {native}",
                    at(fs)
                );
            }
            let old = tone_db(
                &LadderCoefs::from_r(r_of(cut, 96_000.0), res),
                tone,
                96_000.0,
            );
            assert!((old - native).abs() > 1.0, "{cut}: control {old} {native}");
        }
    }
    #[test]
    fn rows_and_shaper_equal_the_image_words() {
        use crate::dsp_image::synth_words as fw;
        use crate::synth::fw_ladder_tables::{ROW0, ROW1, ROW2, ROW4, SHAPER};
        fw::with_core(fw::ORG_CORE2, |m| {
            for (base, row) in [(0, ROW0), (129, ROW1), (258, ROW2), (516, ROW4)] {
                for (i, w) in row.iter().enumerate() {
                    assert_eq!(m.dm(0xC08E3 + base + i as u32), *w, "row +{base} word {i}");
                }
            }
            for (i, w) in SHAPER.iter().enumerate() {
                assert_eq!(m.dm(0xC02DE - 512 + i as u32), *w, "shaper {i}");
            }
            assert_eq!(m.dm(0xC28F4), H1.to_bits());
            assert_eq!(m.dm(0xC28DA), KF_SCALE.to_bits());
        });
    }
}
