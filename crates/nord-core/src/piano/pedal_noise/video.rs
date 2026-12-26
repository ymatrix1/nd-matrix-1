//! The damper pedal of the video voicing: the partials and noise bands of [`table`] on pedal
//! down, damped on pedal up.
//!
//! EMPIRICAL: derived with `tools/pedal_noise_fit.py` from one phone video of a Stage 4 (White
//! Grand, Ped Noise on, a Kawai F10-H set as SP-2). Source, method, fit error and limits:
//! `docs/research/piano-pedal-noise-compare.md` s5. The phone, the speakers and the room colour
//! the spectrum, its gain control may have bent the levels, and the velocity of the chord that
//! sets the level is not known.
//!
//! The fitted sound is the thud made by changing the pedal type with no foot on the pedal: the
//! controller value jumps. The foot presses of the video are mostly the pedal's own mechanics,
//! which are not modelled, so a foot press is the same sound far quieter and a release only damps
//! it. The recording is mono, so both channels are the same. Fixed size: no allocation, lock or
//! I/O.

#[path = "video_table.rs"]
mod table;

use super::noise::Rng;
use table::{BANDS, PARTIALS};

/// Output scale from the recording's units, set so that the thud stands to a velocity-80 D3 F3 A3
/// chord on the factory White Grand as it does to the video's chord.
const VIDEO_LEVEL: f32 = 0.064;

/// A foot press against the thud. EMPIRICAL upper bound: on three of four presses of the video
/// the thud's strongest partial (78.4 Hz) is 43 to 46 dB weaker than in the thud (36 dB on the
/// fourth).
const FOOT_DOWN_DB: f32 = -44.0;
/// Travel time from which a press counts as a foot. ASSUMED: the video has only a jump and a foot
/// (about 0.15 s of faint noise before its knock); between the two the level is interpolated in dB.
const FOOT_TRAVEL_S: f32 = 0.07;
/// Time to -60 dB once the dampers are back. ASSUMED: nothing in the video isolates it.
const DAMPED_T60_S: f32 = 0.25;

/// Q of each of the two band-pass stages of a noise band: together they pass a third octave.
const STAGE_Q: f32 = 2.78;

/// Gain of a press whose pedal travelled for `travel_s` seconds (0 for a jump).
fn press_gain(travel_s: f32) -> f32 {
    let share = (travel_s / FOOT_TRAVEL_S).clamp(0.0, 1.0);
    10.0f32.powf(FOOT_DOWN_DB * share / 20.0)
}

/// Factor per sample that falls 60 dB in `t60_s`.
fn decay(t60_s: f32, sample_rate: f32) -> f32 {
    (-6.907_755 / (t60_s * sample_rate)).exp()
}

/// One decaying sinusoid as a two-pole resonator.
#[derive(Debug, Clone, Copy, Default)]
struct Partial {
    cos: f32,
    free: f32,
    a1: f32,
    a2: f32,
    drive: f32,
    y1: f32,
    y2: f32,
}

impl Partial {
    fn set_radius(&mut self, r: f32) {
        self.a1 = 2.0 * r * self.cos;
        self.a2 = -r * r;
    }
}

/// Two equal band-pass biquads (0 dB at the centre).
#[derive(Debug, Clone, Copy, Default)]
struct Pass {
    b0: f32,
    a1: f32,
    a2: f32,
    s: [[f32; 2]; 2],
}

impl Pass {
    fn new(hz: f32, sample_rate: f32) -> Self {
        let w = std::f32::consts::TAU * hz.min(0.45 * sample_rate) / sample_rate;
        let alpha = w.sin() / (2.0 * STAGE_Q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            s: [[0.0; 2]; 2],
        }
    }

    #[inline]
    fn process(&mut self, mut x: f32) -> f32 {
        for s in &mut self.s {
            let y = self.b0 * x + s[0];
            s[0] = s[1] - self.a1 * y;
            s[1] = -self.b0 * x - self.a2 * y;
            x = y;
        }
        x
    }

    /// Sum of the squared impulse response: the share of white noise power that passes.
    fn energy(mut self, hz: f32, sample_rate: f32) -> f32 {
        let frames = (40.0 * sample_rate / hz) as usize;
        (0..frames)
            .map(|i| self.process(if i == 0 { 1.0 } else { 0.0 }))
            .map(|y| y * y)
            .sum()
    }
}

/// One noise band of the table.
#[derive(Debug, Clone, Copy)]
struct Band {
    rng: Rng,
    pass: Pass,
    /// Level of the white noise that gives the table's RMS out of the filter.
    feed: f32,
    decay: f32,
    level: f32,
}

/// State of the video voicing's damper pedal.
#[derive(Debug, Clone)]
pub(super) struct Video {
    sample_rate: f32,
    partials: [Partial; PARTIALS.len()],
    bands: [Band; BANDS.len()],
    /// Extra decay of the noise while the dampers are down.
    damping: f32,
    awake: bool,
}

impl Video {
    pub(super) fn new(sample_rate: f32, seed: u32) -> Self {
        let partials = std::array::from_fn(|i| {
            let (hz, t60, amp) = PARTIALS[i];
            let w = std::f32::consts::TAU * hz.min(0.45 * sample_rate) / sample_rate;
            let r = decay(t60, sample_rate);
            // Every second partial inverted, as in the fit.
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            let mut p = Partial {
                cos: w.cos(),
                free: r,
                drive: sign * amp * r * w.sin(),
                ..Partial::default()
            };
            p.set_radius(r);
            p
        });
        let bands = std::array::from_fn(|i| {
            let (hz, rms, t60) = BANDS[i];
            let pass = Pass::new(hz, sample_rate);
            Band {
                rng: Rng::new(seed.wrapping_add((i as u32 + 1).wrapping_mul(0x9E37_79B9))),
                pass,
                // Uniform noise in [-1, 1] has a mean square of 1/3.
                feed: rms * (3.0 / pass.energy(hz, sample_rate)).sqrt(),
                decay: decay(t60, sample_rate),
                level: 0.0,
            }
        });
        Self {
            sample_rate,
            partials,
            bands,
            damping: 1.0,
            awake: false,
        }
    }

    pub(super) fn sounding(&self) -> bool {
        self.awake
    }

    /// Stops all sound at once.
    pub(super) fn silence(&mut self) {
        if !self.awake {
            return;
        }
        for p in &mut self.partials {
            p.y1 = 0.0;
            p.y2 = 0.0;
        }
        for b in &mut self.bands {
            b.pass.s = [[0.0; 2]; 2];
            b.level = 0.0;
        }
        self.awake = false;
    }

    /// Pedal down after `travel_s` seconds of travel: the dampers leave the strings.
    pub(super) fn press(&mut self, travel_s: f32) {
        let gain = press_gain(travel_s);
        self.damping = 1.0;
        for p in &mut self.partials {
            p.set_radius(p.free);
            // An impulse into the resonator.
            let y = p.a1 * p.y1 + p.a2 * p.y2 + p.drive * gain;
            p.y2 = p.y1;
            p.y1 = y;
        }
        for b in &mut self.bands {
            b.level = gain;
        }
        self.awake = true;
    }

    /// Pedal up: the dampers end what rings. The release itself is silent.
    pub(super) fn release(&mut self) {
        self.damping = decay(DAMPED_T60_S, self.sample_rate);
        for p in &mut self.partials {
            p.set_radius(p.free.min(self.damping));
        }
    }

    /// One stereo frame. `noise_scale` keeps the noise level the same at every sample rate.
    #[inline]
    pub(super) fn next_frame(&mut self, noise_scale: f32) -> [f32; 2] {
        if !self.awake {
            return [0.0; 2];
        }
        let mut y = 0.0f32;
        let mut ringing = false;
        for p in &mut self.partials {
            let out = p.y1;
            y += out;
            let mut next = p.a1 * p.y1 + p.a2 * p.y2;
            if next.abs() < 1e-12 {
                next = 0.0;
            }
            p.y2 = p.y1;
            p.y1 = next;
            ringing |= p.y1.abs() > 1e-7 || p.y2.abs() > 1e-7;
        }
        for b in &mut self.bands {
            if b.level > 0.0 {
                let white = b.rng.bipolar() * noise_scale;
                y += b.pass.process(white * b.feed * b.level);
                b.level *= b.decay * self.damping;
                if b.level < 1e-4 {
                    b.level = 0.0;
                }
            }
        }
        self.awake = ringing || self.bands.iter().any(|b| b.level > 0.0);
        let y = y * VIDEO_LEVEL;
        [y, y]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn render(v: &mut Video, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|_| {
                let [l, r] = v.next_frame(1.0);
                assert_eq!(l, r, "the recording is mono");
                l
            })
            .collect()
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |m, y| m.max(y.abs()))
    }

    fn db_rms(x: &[f32]) -> f32 {
        10.0 * (x.iter().map(|y| y * y).sum::<f32>() / x.len() as f32).log10()
    }

    fn pressed(travel_s: f32) -> Vec<f32> {
        let mut v = Video::new(FS, 7);
        v.press(travel_s);
        render(&mut v, 96_000)
    }

    #[test]
    fn a_foot_press_is_far_under_a_jump() {
        let ratio = 20.0 * (peak(&pressed(0.15)) / peak(&pressed(0.0))).log10();
        assert!((ratio - FOOT_DOWN_DB).abs() < 0.5, "{ratio}");
        assert_eq!(press_gain(0.15), press_gain(2.0));
        assert!(press_gain(0.02) < press_gain(0.0) && press_gain(0.02) > press_gain(0.15));
    }

    /// The 50 ms envelope of the video's thud: about -10 dB at 0.5 s and -17 dB at 1 s.
    #[test]
    fn the_thud_decays_like_the_video() {
        let out = pressed(0.0);
        let at = |s: f32| db_rms(&out[(s * FS) as usize..][..2400]);
        let half = at(0.5) - at(0.05);
        let one = at(1.0) - at(0.05);
        assert!((-13.0..-5.0).contains(&half), "{half}");
        assert!((-21.0..-11.0).contains(&one), "{one}");
    }

    #[test]
    fn noise_bands_come_out_at_the_table_level() {
        let (hz, t60) = (1000.0, 1000.0);
        let pass = Pass::new(hz, FS);
        let feed = 0.5 * (3.0 / pass.energy(hz, FS)).sqrt();
        let mut band = Band {
            rng: Rng::new(5),
            pass,
            feed,
            decay: decay(t60, FS),
            level: 1.0,
        };
        let out: Vec<f32> = (0..96_000)
            .map(|_| band.pass.process(band.rng.bipolar() * band.feed))
            .collect();
        assert!((db_rms(&out) - 20.0 * 0.5f32.log10()).abs() < 0.7);
    }

    #[test]
    fn a_release_is_silent_and_ends_the_thud() {
        let mut v = Video::new(FS, 7);
        v.release();
        assert_eq!(peak(&render(&mut v, 4800)), 0.0);
        v.press(0.0);
        let thud = db_rms(&render(&mut v, 4800));
        v.release();
        let after = render(&mut v, 48_000);
        assert!(db_rms(&after[14_400..19_200]) < thud - 50.0);
        assert!(!v.sounding());
    }

    #[test]
    fn it_is_deterministic_bounded_and_falls_silent() {
        let run = || {
            let mut v = Video::new(FS, 3);
            v.press(0.0);
            let out = render(&mut v, 40 * 48_000);
            (out, v.sounding())
        };
        let (out, sounding) = run();
        assert!(out.iter().all(|y| y.is_finite() && y.abs() < 0.5));
        assert!(!sounding);
        assert_eq!(out, run().0);
        let mut v = Video::new(FS, 3);
        v.press(0.0);
        v.silence();
        assert_eq!(peak(&render(&mut v, 4800)), 0.0);
    }
}
