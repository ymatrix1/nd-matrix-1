//! Farfisa tone source: the top-octave divider of the PNO core 1 generator `0x122A71`.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.8. Research: `docs/research/organ-farfisa-bass.md`
//! (listing, bit-exact Python model `tools/organ_farfisa_ref.py` checked against the SHARC
//! oracle, closed-form tables fitted in `tools/organ_farfisa_oracle.py tables`).
//!
//! 12 phase accumulators (one per semitone of the octave C0..B0) each feed a ladder of 8 rows
//! (9 for the two lowest). Row `r` reads the doubled phase `phase_(r+1) = 2 phase_r + S`, shapes it
//! into a clipped soft pulse and keeps a one-pole "release" from the previous sample:
//!
//! ```text
//! u = (|phase_r| + OFF) slope_r        y = max(b_r clip(u) + a_r y_prev, clip(u))
//! ```
//!
//! The wheels are free running: the keys act in the processor `0x122B85` (weights over the ring),
//! not here, so this source plugs into the existing drawbar bus like the other wheel sources.
//! Wheel `w` of the 91-wheel bus is MIDI note `24 + w`; the generator's row 0 (notes 12..23) lies
//! below the bus and is dropped, notes 110..114 do not exist in the divider chain (silent).

use super::types::NUM_TONEWHEELS;

/// Oscillators (semitones) of the top octave.
pub const OSCILLATORS: usize = 12;
/// Rows of the longest ladder (oscillators 0 and 1; the others have 8).
pub const ROWS: usize = 9;
/// MIDI note of oscillator 0, row 0.
pub const BASE_NOTE: usize = 12;
/// MIDI note of wheel 0 of the bus.
pub const WHEEL0_NOTE: usize = 24;

/// Phase increment word of oscillator 0 (the stream `S` of the generator, `0xC2AD8`).
///
/// VERIFIED: image word; `round(INC0 2^(n/12))` equals the 12 stream words to one unit (4 of 12
/// differ by +-1, `tools/organ_farfisa_oracle.py tables`), 12-TET to 0.0005 cent.
pub const INC0: f64 = 3_236_192.0;
/// Phase offset added after every doubling, as an unsigned word (`-0.6667` of a half cycle).
///
/// VERIFIED: the single value of the 8 or 9 offset words of every pair in the stream.
/// Checks: `tools/organ_farfisa_oracle.py tables` (phase offset error 0),
/// `golden_rows_match_the_python_model`.
pub const PHASE_OFFSET: u32 = 0xAAAA_AC11;
/// Edge offset `OFF` of every row (float word `0xBF2AAAA7`).
///
/// VERIFIED: constant in all 98 (row, oscillator) entries of the image
/// (`tools/organ_farfisa_oracle.py tables`, offset error 0).
pub const EDGE_OFFSET: f32 = -0.666_666_45;
/// Edge slope of oscillator 0, row 0 (float word `0xC4A5E557`); rows halve it, semitones scale it
/// by `2^(-n/12)`.
///
/// VERIFIED: 98 (row, oscillator) entries, max relative error of the closed form 1.1e-7
/// (`tools/organ_farfisa_oracle.py tables`).
pub const SLOPE0: f64 = -1_327.166_9;
/// Release constant: `a_r = exp(-DECAY_C0 2^r 2^(n/12))` for rows 0..=6.
///
/// VERIFIED: checked against OS v1.66 `lle166/PNO/core1_sram.bin` `DM(0xC2950)` / `DM(0xC2C1A)`
/// over all 84 rows (rows 0..=6, 12 oscillators): max `|a - model|` = 1.04e-6, max relative
/// error on `a` = 1.85e-6, max `|a + b - 1.0|` = 5.96e-8; row 8 has `a = 0.0, b = 1.0`.
/// Check: `python tools/verify_organ_piano_w20_provenance.py`.
pub const DECAY_C0: f64 = 0.004_734_3;
/// Row 7 uses the exponent of row 11 (`a_7 = a_6^32`), row 8 has `a = 0`.
///
/// VERIFIED: checked against OS v1.66 `lle166/PNO/core1_sram.bin` `DM(0xC2950)` / `DM(0xC2C1A)`
/// over all 12 oscillators at row 7: max `|a - model|` = 5.41e-9, implied `log2(exp)` in
/// `10.9986..11.0092` (nearest integer 11 for all 12 oscillators).
/// Check: `python tools/verify_organ_piano_w20_provenance.py`.
const LAST_ROW_EXPONENT: i32 = 11;
/// Frame rate of the DSP images (PNO, ORG, FX, SY) in Hz; equals
/// [`super::lane_mix::FIRMWARE_FRAME_RATE_HZ`] (`44,444,000 / 1024`).
///
/// VERIFIED: OS v1.66 ARM literal `0x47298A58` in `bank0_CODE.bin` (`0x1bf74c`, `0x221e44`,
/// `0x27a6c0`), see `docs/research/dsp-frame-rate.md`.
/// Checked by `tests::pitch_is_twelve_tet_at_the_dsp_rate`.
pub const DSP_FRAME_RATE: f64 = super::lane_mix::FIRMWARE_FRAME_RATE_HZ;

/// Rows of oscillator `osc`.
pub const fn rows_of(osc: usize) -> usize {
    if osc < 2 {
        ROWS
    } else {
        ROWS - 1
    }
}

/// Phase increment per call of oscillator `osc` (the firmware stream word).
pub fn inc_word(osc: usize) -> u32 {
    (INC0 * (osc as f64 / 12.0).exp2()).round() as u32
}

/// Phase step per DSP frame: `ssf(0.5, inc)` = `inc / 2` (K = 0.5 with the image fine word).
pub fn frame_step(osc: usize) -> u32 {
    inc_word(osc) >> 1
}

/// MIDI note of oscillator `osc`, row `row`.
pub const fn note_of(osc: usize, row: usize) -> usize {
    BASE_NOTE + osc + 12 * row
}

/// Bus wheel of oscillator `osc`, row `row`, or `None` below wheel 0 (row 0) or above the chain.
pub const fn wheel_of(osc: usize, row: usize) -> Option<usize> {
    let note = note_of(osc, row);
    if note < WHEEL0_NOTE || note - WHEEL0_NOTE >= NUM_TONEWHEELS {
        None
    } else {
        Some(note - WHEEL0_NOTE)
    }
}

/// One value per oscillator.
type Lanes<T> = [T; OSCILLATORS];

/// The 12 oscillators with their ladders, one array per row, so that the compiler runs the
/// oscillators of a row side by side.
#[derive(Debug, Clone)]
pub struct FarfisaWheels {
    phase: Lanes<u32>,
    step: Lanes<u32>,
    slope: [Lanes<f32>; ROWS],
    /// `a`: weight of the previous output (release).
    keep: [Lanes<f32>; ROWS],
    /// `b = 1 - a`: weight of the clipped pulse.
    mix: [Lanes<f32>; ROWS],
    prev: [Lanes<f32>; ROWS],
    /// [`inc_word`] of every oscillator, kept so the vibrato does not derive them per sample.
    inc: [u32; OSCILLATORS],
    /// Step factor of the last [`Self::retune`] (rate ratio times fine tune).
    scale: f64,
}

impl FarfisaWheels {
    /// All phases and outputs zero (the firmware's start state), tuned to the DSP frame rate.
    pub fn new() -> Self {
        let zero = [[0.0; OSCILLATORS]; ROWS];
        let mut w = Self {
            phase: [0; OSCILLATORS],
            step: [0; OSCILLATORS],
            slope: zero,
            keep: zero,
            mix: zero,
            prev: zero,
            inc: std::array::from_fn(inc_word),
            scale: 1.0,
        };
        w.retune(DSP_FRAME_RATE as f32, 0.0);
        w
    }

    /// Retunes for `sample_rate` and `fine_cents`: phase steps keep the pitch, edge widths and
    /// release times keep their length in samples (`rho` = DSP frame rate / sample rate).
    pub fn retune(&mut self, sample_rate: f32, fine_cents: f32) {
        let rho = DSP_FRAME_RATE / f64::from(sample_rate);
        let fine = (f64::from(fine_cents) / 1200.0).exp2();
        self.scale = rho * fine;
        for n in 0..OSCILLATORS {
            let semitone = (n as f64 / 12.0).exp2();
            self.step[n] = (f64::from(frame_step(n)) * rho * fine).round() as u32;
            for r in 0..rows_of(n) {
                let exponent = if r < 7 { r as i32 } else { LAST_ROW_EXPONENT };
                let a = if r > 7 {
                    0.0
                } else {
                    (-DECAY_C0 * f64::from(exponent).exp2() * semitone * rho).exp()
                };
                self.slope[r][n] = (SLOPE0 * (-(r as f64)).exp2() / semitone / rho) as f32;
                self.keep[r][n] = a as f32;
                self.mix[r][n] = (1.0 - a) as f32;
            }
        }
    }

    /// Sets the phase steps to the generator's multiplier word `k` (`2^30` = unmodulated), the
    /// vibrato of the LFO ([`super::farfisa_lfo`]).
    pub(super) fn set_multiplier(&mut self, k: i64) {
        for (out, &inc) in self.step.iter_mut().zip(&self.inc) {
            let step = (k * i64::from(inc)) >> 31;
            *out = (step as f64 * self.scale).round() as u32;
        }
    }

    /// Advances one sample and writes every (row, oscillator) output into `rows` (`rows[r][n]`).
    pub fn advance_rows(&mut self, rows: &mut [[f32; OSCILLATORS]; ROWS]) {
        for (phase, step) in self.phase.iter_mut().zip(self.step) {
            *phase = phase.wrapping_add(step);
        }
        let mut ph = self.phase;
        for (r, row) in rows.iter_mut().enumerate().take(ROWS - 1) {
            self.shape::<OSCILLATORS>(r, &mut ph, row);
        }
        // only the two lowest oscillators have the last row
        self.shape::<2>(ROWS - 1, &mut ph, &mut rows[ROWS - 1]);
    }

    /// Row `r` of the first `N` oscillators; `ph` moves on to the next row.
    #[inline(always)]
    fn shape<const N: usize>(&mut self, r: usize, ph: &mut Lanes<u32>, out: &mut Lanes<f32>) {
        const INV_HALF: f32 = 1.0 / 2_147_483_648.0;
        let (slope, keep, mix) = (&self.slope[r], &self.keep[r], &self.mix[r]);
        let prev = &mut self.prev[r];
        for n in 0..N {
            let x = (ph[n] as i32 as f32 * INV_HALF).abs();
            let clipped = ((x + EDGE_OFFSET) * slope[n]).clamp(-1.0, 1.0);
            let y = (mix[n] * clipped + keep[n] * prev[n]).max(clipped);
            prev[n] = y;
            out[n] = y;
            ph[n] = ph[n].wrapping_shl(1).wrapping_add(PHASE_OFFSET);
        }
    }

    /// Advances one sample and writes the 91 bus wheels (silent where the divider has no note).
    pub fn advance(&mut self, out: &mut [f32; NUM_TONEWHEELS]) {
        let mut rows = [[0.0f32; OSCILLATORS]; ROWS];
        self.advance_rows(&mut rows);
        out.fill(0.0);
        for (r, row) in rows.iter().enumerate() {
            for (n, &y) in row.iter().enumerate() {
                if r < rows_of(n) {
                    if let Some(w) = wheel_of(n, r) {
                        out[w] = y;
                    }
                }
            }
        }
    }
}

impl Default for FarfisaWheels {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_the_oracle_stream_words() {
        // stream words of the pass image (VERIFIED, oracle): oscillators 0, 1, 2, 3, 11
        let oracle = [
            (0usize, 0x31_6160u32),
            (1, 0x34_5112),
            (2, 0x37_6D76),
            (3, 0x3A_B936),
            (11, 0x5D_37BD),
        ];
        for (n, word) in oracle {
            let diff = i64::from(inc_word(n)) - i64::from(word);
            assert!(diff.abs() <= 1, "oscillator {n}: {diff}");
        }
        assert_eq!(frame_step(0), 0x18_B0B0);
    }

    #[test]
    fn row_counts_wheel_map_and_notes() {
        assert_eq!(rows_of(0), 9);
        assert_eq!(rows_of(1), 9);
        assert_eq!(rows_of(2), 8);
        assert_eq!(note_of(0, 0), 12);
        assert_eq!(wheel_of(0, 0), None);
        assert_eq!(wheel_of(0, 1), Some(0));
        assert_eq!(wheel_of(11, 7), Some(83));
        assert_eq!(wheel_of(1, 8), Some(85));
        assert_eq!(
            wheel_of(2, 8),
            Some(86),
            "the map does not know the row counts"
        );
    }

    #[test]
    fn pitch_is_twelve_tet_at_the_dsp_rate() {
        // oscillator 0 row 0 = C0 = 16.3516 Hz: step cycles per frame x frame rate
        let hz = f64::from(frame_step(0)) / 4_294_967_296.0 * DSP_FRAME_RATE;
        assert!((hz / 16.351_598 - 1.0).abs() < 1e-5, "{hz}");
        let a = f64::from(frame_step(9)) / f64::from(frame_step(0));
        assert!((a - 2f64.powf(0.75)).abs() < 1e-6);
    }

    #[test]
    fn golden_rows_match_the_python_model() {
        // tools/organ_farfisa_oracle.py golden: the bit-exact model on the closed-form tables
        use super::super::farfisa_golden as g;
        let mut w = FarfisaWheels::new();
        let mut rows = [[0.0f32; OSCILLATORS]; ROWS];
        let mut worst = 0.0f32;
        for frame in 0..=*g::FRAMES.last().unwrap() {
            w.advance_rows(&mut rows);
            if let Some(k) = g::FRAMES.iter().position(|&f| f == frame) {
                for (r, want_row) in g::ROWS[k].iter().enumerate() {
                    for (&n, &want) in g::OSCILLATORS.iter().zip(want_row.iter()) {
                        if r < rows_of(n) {
                            worst = worst.max((rows[r][n] - want).abs());
                        }
                    }
                }
            }
        }
        assert!(worst < 2e-4, "max error {worst}");
    }

    /// The rows of one oscillator after the other, the plain form of [`FarfisaWheels::shape`].
    #[test]
    fn the_row_wise_loop_equals_one_oscillator_at_a_time() {
        for (fs, cents) in [(43_402.6, 0.0), (48_000.0, -7.0), (96_000.0, 33.0)] {
            let mut w = FarfisaWheels::new();
            w.retune(fs, cents);
            let (mut phase, mut prev) = (w.phase, w.prev);
            let mut rows = [[0.0f32; OSCILLATORS]; ROWS];
            for frame in 0..20_000 {
                w.advance_rows(&mut rows);
                for n in 0..OSCILLATORS {
                    phase[n] = phase[n].wrapping_add(w.step[n]);
                    let mut ph = phase[n];
                    for r in 0..rows_of(n) {
                        let x = (ph as i32 as f32 * (1.0 / 2_147_483_648.0)).abs();
                        let c = ((x + EDGE_OFFSET) * w.slope[r][n]).clamp(-1.0, 1.0);
                        let y = (w.mix[r][n] * c + w.keep[r][n] * prev[r][n]).max(c);
                        prev[r][n] = y;
                        assert_eq!(rows[r][n].to_bits(), y.to_bits(), "{frame} {r} {n}");
                        ph = ph.wrapping_shl(1).wrapping_add(PHASE_OFFSET);
                    }
                }
            }
            assert!(rows[ROWS - 1][2..].iter().all(|&y| y == 0.0));
        }
    }

    #[test]
    fn outputs_are_bounded_pulses_with_release() {
        let mut w = FarfisaWheels::new();
        let mut rows = [[0.0f32; OSCILLATORS]; ROWS];
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for _ in 0..20_000 {
            w.advance_rows(&mut rows);
            lo = lo.min(rows[3][0]);
            hi = hi.max(rows[3][0]);
        }
        // oscillator 0 row 3 (note 48): pulse swinging between about -0.97 and 1 (the one-pole release keeps the low level from settling)
        assert!(lo >= -1.0 - 1e-6 && hi <= 1.0 + 1e-6, "{lo} {hi}");
        assert!(lo < -0.9 && hi > 0.99, "{lo} {hi}");
    }

    #[test]
    fn advance_fills_the_bus_and_leaves_the_top_silent() {
        let mut w = FarfisaWheels::new();
        let mut bus = [0.0f32; NUM_TONEWHEELS];
        let mut peak = [0.0f32; NUM_TONEWHEELS];
        for _ in 0..30_000 {
            w.advance(&mut bus);
            for (p, &b) in peak.iter_mut().zip(bus.iter()) {
                *p = p.max(b.abs());
            }
        }
        assert!(peak[..86].iter().all(|&p| p > 0.5));
        assert!(peak[86..].iter().all(|&p| p == 0.0));
    }

    #[test]
    fn sample_rate_keeps_the_pitch() {
        let count = |fs: f32| {
            let mut w = FarfisaWheels::new();
            w.retune(fs, 0.0);
            let mut rows = [[0.0f32; OSCILLATORS]; ROWS];
            let (mut prev, mut n) = (0.0f32, 0u32);
            for _ in 0..(fs as usize * 4) {
                w.advance_rows(&mut rows);
                let y = rows[4][0]; // note 12 + 48 = 60? oscillator 0 row 4 = C4
                if prev < 0.0 && y >= 0.0 {
                    n += 1;
                }
                prev = y;
            }
            f64::from(n) / 4.0
        };
        let (a, b) = (count(43_402.6), count(48_000.0));
        assert!((a - 261.63).abs() < 1.0, "{a}");
        assert!((b - 261.63).abs() < 1.0, "{b}");
    }

    #[test]
    fn the_unit_multiplier_is_the_retuned_step() {
        let mut w = FarfisaWheels::new();
        for fs in [DSP_FRAME_RATE as f32, 48_000.0] {
            w.retune(fs, 3.0);
            let want = w.step[7];
            w.set_multiplier(1 << 30);
            assert!(w.step[7].abs_diff(want) <= 1, "{fs}");
            w.set_multiplier((1 << 30) + (1 << 23));
            assert!(w.step[7] > want);
        }
    }

    #[test]
    fn fine_tune_shifts_the_steps_by_cents() {
        let (mut a, mut b) = (FarfisaWheels::new(), FarfisaWheels::new());
        a.retune(48_000.0, 0.0);
        b.retune(48_000.0, 100.0);
        let ratio = f64::from(b.step[5]) / f64::from(a.step[5]);
        assert!((1200.0 * ratio.log2() - 100.0).abs() < 0.01);
    }

    /// The stream and row tables of the generator in the image (`DM 0xC2AD8`, `0xC2950`; row
    /// counts `0xC2C1A`), PNO core 1 loader data of the user's OS update file.
    #[test]
    fn the_constants_are_the_image_words() {
        let Some(sram) = super::super::vox_data::image_pno_sram() else {
            return;
        };
        let word = |a: u32| crate::dsp_image::ldr::dm_word(&sram, a);
        let (mut t, mut s) = (0xC_2950u32, 0xC_2AD8u32);
        for pair in 0..6 {
            let rows = word(0xC_2C1A + pair);
            for lane in 0..2 {
                let osc = (2 * pair + lane) as usize;
                assert_eq!(rows as usize, rows_of(2 * pair as usize), "rows of {osc}");
                assert!(word(s + lane).abs_diff(inc_word(osc)) <= 1, "inc {osc}");
            }
            if pair == 0 {
                assert_eq!(f64::from(word(s)), INC0);
            }
            s += 4;
            for r in 0..rows {
                for lane in 0..2 {
                    let osc = f64::from(2 * pair + lane);
                    assert_eq!(word(s + lane), PHASE_OFFSET);
                    assert_eq!(word(t + lane), EDGE_OFFSET.to_bits());
                    let slope = f64::from(f32::from_bits(word(t + 2 + lane)));
                    let want = SLOPE0 * (-f64::from(r)).exp2() * (-osc / 12.0).exp2();
                    assert!(
                        (want / slope - 1.0).abs() < 1.5e-7,
                        "slope {osc} {r}: {slope}"
                    );
                }
                s += 2;
                t += 8;
            }
        }
    }
}
