//! Vox 36-sine bank: the second half of the PNO Core1 post stage `0x12272D` (section 3.4 of
//! `docs/research/organ-post-stage.md`), the source of the 12 bucket words (rows 84..95) of the
//! 96-word block that the output stage weights.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.7; golden vectors `vox_golden.rs` from the
//! bit-exact model `tools/organ_post_ref.py` (`sines`), data `vox_data.rs`. Per firmware frame:
//!
//! ```text
//! base   = B (1 + mod) = 2 B m                     B = DM(0xE2BE0) / 2^31, m = the note pitch factor
//! ph_j  += base L_j                                L_j = DM(0xE2C8E + j), words of the 32-bit phase
//! u      = 2 |s_j| - 1                             s_j = signed phase -1..1 (one cycle per wrap)
//! y_j    = u g_j (((c7 u^2 + c5) u^2 + c3) u^2 + c1)     (about g_j sin(pi u / 2))
//! bucket[b(j)] += y_j      b(j) = j for j < 12, j - 12, j - 24 (j < 32), j - 32 for the groups
//! ```
//!
//! At the image base word the sines run at 0.096 (j = 0) to 0.45 cycles per frame, 4.2 to
//! 19.5 kHz at the firmware frame rate: not pitch carriers; they are the top rows of the Vox key
//! map (keys above C6 with the 2' footage fold onto them). Everything is allocated in `new()`.

use super::lane_mix::FIRMWARE_FRAME_RATE_HZ;
use super::vox_data::{VoxData, SINES as DATA_SINES};

/// Number of sine oscillators.
pub const SINES: usize = DATA_SINES;
/// Number of bucket words (rows 84..95 of the block).
pub const BUCKETS: usize = 12;

const COUNTS: f64 = 4_294_967_296.0;
const WORD: f64 = 2_147_483_648.0;

/// The 36 sine oscillators of the post stage (state preallocated).
#[derive(Debug, Clone)]
pub struct VoxSines {
    /// 32.32 fixed point phases (the high word is the DM word).
    phase: [u64; SINES],
    ladder: [f64; SINES],
    gain: [f32; SINES],
    poly: [f32; 4],
    base: u32,
    bucket: [u8; SINES],
    scale: f64,
}

fn group_gain(data: &VoxData, j: usize) -> f32 {
    let g = match j {
        0..=11 => 0,
        12..=23 => 1,
        24..=31 => 2,
        _ => 3,
    };
    f32::from_bits(data.sine_gain_words[g])
}

fn group_phase(data: &VoxData, j: usize) -> u64 {
    let g = match j {
        0..=23 => 0,
        24..=31 => 1,
        _ => 2,
    };
    u64::from(data.sine_start[g]) << 32
}

/// Pitch of the stand-in sine of bucket 0 (C8), in Hz.
///
/// ASSUMED: one sine per row from C8 up in equal temperament, unit level. It keeps the top rows
/// audible without the OS update file; no firmware words.
const STAND_IN_HZ: f64 = 4186.009;

impl VoxSines {
    /// Bank without the OS update file: one unit sine per bucket (the other sines at zero level),
    /// pitched from [`STAND_IN_HZ`], with a Taylor polynomial for `sin(pi u / 2)`.
    pub(super) fn stand_in(fs: f32) -> Self {
        use std::f64::consts::FRAC_PI_2 as H;
        let mut s = Self {
            phase: [0; SINES],
            // phase step per firmware frame as a fraction of 2^32 (`base` is 1.0)
            ladder: std::array::from_fn(|j| {
                let hz = STAND_IN_HZ * ((j % BUCKETS) as f64 / 12.0).exp2();
                hz / FIRMWARE_FRAME_RATE_HZ * COUNTS
            }),
            gain: std::array::from_fn(|j| if j < BUCKETS { 1.0 } else { 0.0 }),
            poly: [
                (-H.powi(7) / 5040.0) as f32,
                (H.powi(5) / 120.0) as f32,
                (-H.powi(3) / 6.0) as f32,
                H as f32,
            ],
            base: WORD as u32,
            bucket: std::array::from_fn(|j| (j % BUCKETS) as u8),
            scale: 1.0,
        };
        s.set_sample_rate(fs);
        s
    }

    /// Bank at the image start phases, engine rate `fs`.
    pub(super) fn new(fs: f32, data: &VoxData) -> Self {
        let mut s = Self {
            phase: std::array::from_fn(|j| group_phase(data, j)),
            ladder: std::array::from_fn(|j| f64::from(data.sine_ladder[j])),
            gain: std::array::from_fn(|j| group_gain(data, j)),
            poly: data.sine_poly_words.map(f32::from_bits),
            base: data.sine_base,
            bucket: data.sine_bucket,
            scale: 1.0,
        };
        s.set_sample_rate(fs);
        s
    }

    /// Re-derives the rate conversion (phases kept).
    pub fn set_sample_rate(&mut self, fs: f32) {
        self.scale = FIRMWARE_FRAME_RATE_HZ / f64::from(fs.max(8000.0));
    }

    /// One frame: `two_m = 1 + mod` (twice the note pitch factor) advances the 36 phases and the
    /// 12 bucket sums are written to `out`.
    pub fn step(&mut self, two_m: f32, out: &mut [f32; BUCKETS]) {
        let per_word = f64::from(self.base) / WORD * f64::from(two_m) * self.scale * COUNTS;
        out.fill(0.0);
        for (j, ((ph, &l), &g)) in self
            .phase
            .iter_mut()
            .zip(&self.ladder)
            .zip(&self.gain)
            .enumerate()
        {
            *ph = ph.wrapping_add((per_word * l) as u64);
            let s = ((*ph >> 32) as u32 as i32) as f32 / WORD as f32;
            let u = 2.0 * s.abs() - 1.0;
            let u2 = u * u;
            let [c7, c5, c3, c1] = self.poly;
            let p = ((c7 * u2 + c5) * u2 + c3) * u2 + c1;
            out[usize::from(self.bucket[j])] += u * g * p;
        }
    }
}

#[cfg(test)]
/// Bucket of sine `j` (closed form of the image table): `DM(0x95E22 + 2 (j >> 1)) + (j & 1)`
/// (VERIFIED, `tools/organ_vox_image.py check`).
fn bucket(j: usize) -> u8 {
    match j {
        0..=11 => j as u8,
        12..=23 => (j - 12) as u8,
        24..=31 => (j - 24) as u8,
        _ => (j - 32) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::super::vox_data::real_data;
    use super::super::vox_golden as g;
    use super::*;

    fn bank_of(fs: f32) -> VoxSines {
        VoxSines::new(fs, &VoxData::synthetic())
    }

    #[test]
    fn ladder_is_the_closed_form_of_the_image_words() {
        let Some(data) = real_data() else { return };
        for (j, &word) in data.sine_ladder.iter().enumerate() {
            let fold = match j {
                0..=23 => 1.0,
                24..=31 => 0.75,
                _ => 0.63,
            };
            let want =
                (f64::from(0x1AE8_9F99u32) * (j as f64 / 12.0).exp2() * fold).min(WORD - 1.0);
            let got = f64::from(word);
            assert!((got / want - 1.0).abs() < 1e-3, "{j}: {got} {want}"); // 0.75 and 0.63 are rounded
        }
    }

    #[test]
    fn buckets_cover_twelve_words_in_octave_groups() {
        let data = real_data();
        let mut count = [0usize; BUCKETS];
        for j in 0..SINES {
            count[usize::from(bucket(j))] += 1;
            if let Some(data) = &data {
                assert_eq!(bucket(j), data.sine_bucket[j], "{j}");
            }
        }
        assert_eq!(count, [4, 4, 4, 4, 3, 3, 3, 3, 2, 2, 2, 2]);
    }

    #[test]
    fn golden_buckets_match_the_python_model() {
        let Some(data) = real_data() else { return };
        let mut bank = VoxSines::new(FIRMWARE_FRAME_RATE_HZ as f32, &data);
        let mut out = [0.0f32; BUCKETS];
        let mut worst = 0.0f32;
        for f in 0..g::FRAMES {
            bank.step(1.0, &mut out);
            if f % g::STRIDE == 0 {
                for (b, &y) in out.iter().enumerate() {
                    worst = worst.max((y - g::B_PLAIN[f / g::STRIDE][b]).abs());
                }
            }
        }
        assert!(worst < 1e-3, "max {worst}");
    }

    #[test]
    fn one_sine_runs_at_the_image_rate_and_reaches_its_gain() {
        let Some(data) = real_data() else { return };
        let mut bank = VoxSines::new(FIRMWARE_FRAME_RATE_HZ as f32, &data);
        let mut out = [0.0f32; BUCKETS];
        let before = bank.phase[0];
        bank.step(1.0, &mut out);
        let cycles = bank.phase[0].wrapping_sub(before) as f64 / (COUNTS * COUNTS);
        let want = f64::from(data.sine_base) / WORD * f64::from(data.sine_ladder[0]) / COUNTS;
        assert!((cycles / want - 1.0).abs() < 1e-6, "{cycles} {want}");
        // 0.096 cycles per frame = 4.2 kHz at the firmware frame rate
        assert!((cycles * FIRMWARE_FRAME_RATE_HZ - 4_180.0).abs() < 30.0);
        let mut peak = 0.0f32;
        for _ in 0..200 {
            bank.step(1.0, &mut out);
            peak = peak.max(out[0].abs());
        }
        assert!(peak > 0.9 && peak < 1.5, "{peak}"); // sines 0, 12, 24, 32 share bucket 0
    }

    #[test]
    fn frequency_follows_the_pitch_factor_and_engine_rate() {
        let rate = |fs: f32, two_m: f32| {
            let mut b = bank_of(fs);
            let mut out = [0.0f32; BUCKETS];
            let before = b.phase[5];
            b.step(two_m, &mut out);
            b.phase[5].wrapping_sub(before) as f64 / (COUNTS * COUNTS) * f64::from(fs)
        };
        let a = rate(FIRMWARE_FRAME_RATE_HZ as f32, 1.0);
        assert!((rate(48_000.0, 1.0) / a - 1.0).abs() < 1e-6);
        assert!((rate(48_000.0, 1.01) / a - 1.01).abs() < 1e-6);
    }

    #[test]
    fn the_stand_in_bank_puts_one_unit_sine_in_every_bucket() {
        let mut bank = VoxSines::stand_in(48_000.0);
        let mut out = [0.0f32; BUCKETS];
        let mut peak = [0.0f32; BUCKETS];
        for _ in 0..4800 {
            bank.step(1.0, &mut out);
            for (p, v) in peak.iter_mut().zip(out) {
                *p = p.max(v.abs());
            }
        }
        assert!(peak.iter().all(|&p| p > 0.99 && p < 1.001), "{peak:?}");
        let before = bank.phase[0];
        bank.step(1.0, &mut out);
        let cycles = bank.phase[0].wrapping_sub(before) as f64 / (COUNTS * COUNTS);
        assert!((cycles * 48_000.0 - STAND_IN_HZ).abs() < 0.1);
    }

    #[test]
    fn output_is_finite_and_bounded() {
        let mut bank = bank_of(48_000.0);
        let mut out = [0.0f32; BUCKETS];
        for _ in 0..20_000 {
            bank.step(1.035, &mut out);
            assert!(out.iter().all(|v| v.is_finite() && v.abs() < 4.0));
        }
    }
}
