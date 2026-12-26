//! The damper pedal of the video voicing: modes, a short broadband tail and a release burst.
//!
//! EMPIRICAL: every `VIDEO_*`, `FELT_*`, `BURST_*` and `FOOT_*` constant is fitted to the sound
//! track of one phone video of a Stage 4 (White Grand, Ped Noise on, a Kawai F10-H set as SP-2,
//! owner-supplied, 2026-12-26; not committed). Method, numbers, fit error and limits are in
//! `docs/research/piano-pedal-noise-compare.md`. The phone, the speakers and the room colour the
//! spectrum, its gain control may have bent the levels, and the velocity of the chord that sets the
//! level is not known.
//!
//! The reference for pedal down is the thud made by changing the pedal type with no foot on the
//! pedal: the controller value jumps. A foot press is the same sound much quieter. Fixed size: no
//! allocation, lock or I/O.

use super::bank::{Bank, ModeSpec, MODES};
use super::noise::{Band, Rng};

const fn mode(hz: f32, t60_s: f32, down: f32, up: f32) -> ModeSpec {
    ModeSpec {
        hz,
        t60_s,
        gain: [down, up, 0.0, 0.0],
    }
}

/// Modes: frequency, time to -60 dB, amplitude on pedal down and on pedal up. Pedal down is a
/// least-squares fit of the thud's band envelopes over 2.2 s (mean error 2 to 4 dB per band under
/// 500 Hz). The times of 6 s are the bound of the fit. ASSUMED: the split of the pedal-up gains,
/// set by hand towards the 100 to 200 Hz of the three foot releases.
const VIDEO_MODES: [ModeSpec; MODES] = [
    mode(53.4, 5.3, 0.150, 0.05),
    mode(78.3, 4.5, 0.611, 0.20),
    mode(91.3, 6.0, 0.305, 0.35),
    mode(110.4, 5.7, 0.006, 0.55),
    mode(118.2, 6.0, 0.070, 0.70),
    mode(125.1, 6.0, 0.457, 0.85),
    mode(129.6, 5.0, 0.018, 1.00),
    mode(145.1, 0.62, 1.000, 0.90),
    mode(162.4, 6.0, 0.122, 0.60),
    mode(223.8, 6.0, 0.114, 0.03),
    mode(263.9, 0.85, 0.330, 0.0),
    mode(439.0, 6.0, 0.324, 0.0),
];

/// Contact time of the pedal-down knock (from the fit) and of the pedal-up one.
const VIDEO_DOWN_CONTACT_S: f32 = 0.004;
const VIDEO_UP_CONTACT_S: f32 = 0.020;

/// Output scale, set so that the thud peaks 2 dB under a velocity-80 D3 F3 A3 chord on the factory
/// White Grand (the video's thud: 1 to 6 dB under its chord).
const VIDEO_LEVEL: f32 = 0.025;

/// Broadband tail of the thud above the modes: band (12 dB per octave), level and decay time constant.
const FELT_BAND_HZ: (f32, f32) = (350.0, 700.0);
const FELT_GAIN: f32 = 0.55;
const FELT_TAU_S: f32 = 0.25;

/// Release burst: band (12 dB per octave), level, rise, hold and decay time constant.
const BURST_BAND_HZ: (f32, f32) = (90.0, 190.0);
const BURST_GAIN: f32 = 28.0;
const BURST_RISE_S: f32 = 0.030;
const BURST_HOLD_S: f32 = 0.100;
const BURST_TAU_S: f32 = 0.040;
/// Decay of the modes once the dampers are back.
const DAMPED_T60_S: f32 = 0.25;

/// A foot press and a release against the thud. In the video the foot's presses and releases peak
/// 32 to 35 dB under it, mechanical noise of the pedal included.
const FOOT_DOWN_DB: f32 = -35.0;
const FOOT_UP_GAIN: f32 = 0.022;
/// Travel time from which a press counts as a foot. ASSUMED: the video has only a jump and a foot
/// (about 0.15 s of faint noise before its knock); between the two the level is interpolated in dB.
const FOOT_TRAVEL_S: f32 = 0.07;

/// Gain of a press whose pedal travelled for `travel_s` seconds (0 for a jump).
fn press_gain(travel_s: f32) -> f32 {
    let share = (travel_s / FOOT_TRAVEL_S).clamp(0.0, 1.0);
    10.0f32.powf(FOOT_DOWN_DB * share / 20.0)
}

/// One raised-cosine contact pulse of unit area, then silence.
#[derive(Debug, Clone, Copy, Default)]
struct Knock {
    age: u32,
    len: u32,
    gain: f32,
}

impl Knock {
    fn start(&mut self, gain: f32, contact_s: f32, sample_rate: f32) {
        *self = Self {
            age: 0,
            len: ((contact_s * sample_rate) as u32).max(2),
            gain,
        };
    }

    fn step(&mut self) -> f32 {
        if self.age >= self.len {
            return 0.0;
        }
        let x = (self.age as f32 + 0.5) / self.len as f32;
        self.age += 1;
        self.gain * (1.0 - (std::f32::consts::TAU * x).cos()) / self.len as f32
    }
}

/// Noise level over time: linear rise, hold, exponential decay.
#[derive(Debug, Clone, Copy, Default)]
struct Envelope {
    age: u32,
    gain: f32,
    rise: f32,
    hold: f32,
    tau: f32,
}

impl Envelope {
    fn start(&mut self, gain: f32, [rise_s, hold_s, tau_s]: [f32; 3], sample_rate: f32) {
        *self = Self {
            age: 0,
            gain,
            rise: (rise_s * sample_rate).max(1.0),
            hold: hold_s * sample_rate,
            tau: tau_s * sample_rate,
        };
    }

    fn step(&mut self) -> f32 {
        if self.gain == 0.0 {
            return 0.0;
        }
        let t = self.age as f32;
        self.age += 1;
        if t < self.rise {
            return self.gain * t / self.rise;
        }
        let level = self.gain * (-(t - self.rise - self.hold).max(0.0) / self.tau).exp();
        if level < 1e-5 {
            self.gain = 0.0;
        }
        level
    }
}

/// State of the video voicing's damper pedal.
#[derive(Debug, Clone)]
pub(super) struct Video {
    sample_rate: f32,
    rng: Rng,
    bank: Bank,
    down: Knock,
    up: Knock,
    felt: Envelope,
    burst: Envelope,
    felt_band: [[Band; 2]; 2],
    burst_band: [[Band; 2]; 2],
    awake: bool,
}

impl Video {
    pub(super) fn new(sample_rate: f32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let bank = Bank::with_modes(&VIDEO_MODES, sample_rate, &mut rng);
        let band = |(lo, hi): (f32, f32)| Band::new(lo, hi, sample_rate);
        Self {
            sample_rate,
            rng,
            bank,
            down: Knock::default(),
            up: Knock::default(),
            felt: Envelope::default(),
            burst: Envelope::default(),
            felt_band: [[band(FELT_BAND_HZ); 2]; 2],
            burst_band: [[band(BURST_BAND_HZ); 2]; 2],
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
        self.bank.clear();
        self.down = Knock::default();
        self.up = Knock::default();
        self.felt = Envelope::default();
        self.burst = Envelope::default();
        for band in self
            .felt_band
            .iter_mut()
            .flatten()
            .chain(self.burst_band.iter_mut().flatten())
        {
            band.clear();
        }
        self.awake = false;
    }

    /// Pedal down after `travel_s` seconds of travel: the dampers leave the strings.
    pub(super) fn press(&mut self, travel_s: f32) {
        let gain = press_gain(travel_s);
        self.bank.damp(None, self.sample_rate);
        self.down
            .start(gain, VIDEO_DOWN_CONTACT_S, self.sample_rate);
        self.felt
            .start(gain * FELT_GAIN, [0.01, 0.0, FELT_TAU_S], self.sample_rate);
        self.awake = true;
    }

    /// Pedal up. Its level does not follow the travel: the video holds no loud release.
    pub(super) fn release(&mut self) {
        self.bank.damp(Some(DAMPED_T60_S), self.sample_rate);
        self.up
            .start(FOOT_UP_GAIN, VIDEO_UP_CONTACT_S, self.sample_rate);
        self.felt = Envelope::default();
        let times = [BURST_RISE_S, BURST_HOLD_S, BURST_TAU_S];
        self.burst
            .start(FOOT_UP_GAIN * BURST_GAIN, times, self.sample_rate);
        self.awake = true;
    }

    /// One stereo frame. `noise_scale` keeps the noise level the same at every sample rate.
    #[inline]
    pub(super) fn next_frame(&mut self, noise_scale: f32) -> [f32; 2] {
        if !self.awake {
            return [0.0; 2];
        }
        let (down, up) = (self.down.step(), self.up.step());
        let mut force = [0.0f32; MODES];
        for (f, spec) in force.iter_mut().zip(&VIDEO_MODES) {
            *f = down * spec.gain[0] + up * spec.gain[1];
        }
        let mut out = self.bank.process(&force);
        let (felt, burst) = (self.felt.step(), self.burst.step());
        for (ch, y) in out.iter_mut().enumerate() {
            let white = self.rng.bipolar() * noise_scale;
            let high = self.felt_band[ch][0].process(white * felt);
            *y += self.felt_band[ch][1].process(high);
            let low = self.burst_band[ch][0].process(white * burst);
            *y += self.burst_band[ch][1].process(low);
            *y *= VIDEO_LEVEL;
        }
        self.awake = self.bank.ringing() || self.felt.gain > 0.0 || self.burst.gain > 0.0;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn render(v: &mut Video, frames: usize) -> Vec<[f32; 2]> {
        (0..frames).map(|_| v.next_frame(1.0)).collect()
    }

    fn peak(x: &[[f32; 2]]) -> f32 {
        x.iter().flatten().fold(0.0, |m, y| m.max(y.abs()))
    }

    fn rms(x: &[[f32; 2]]) -> f32 {
        let sum: f32 = x.iter().flatten().map(|y| y * y).sum();
        (sum / (2 * x.len()) as f32).sqrt()
    }

    fn db(ratio: f32) -> f32 {
        20.0 * ratio.log10()
    }

    fn pressed(travel_s: f32) -> Vec<[f32; 2]> {
        let mut v = Video::new(FS, 7);
        v.press(travel_s);
        render(&mut v, 96_000)
    }

    #[test]
    fn a_foot_press_is_far_under_a_jump() {
        let jump = peak(&pressed(0.0));
        let foot = peak(&pressed(0.15));
        assert!((db(foot / jump) - FOOT_DOWN_DB).abs() < 1.5);
        assert_eq!(press_gain(0.15), press_gain(2.0));
        assert!(press_gain(0.02) < press_gain(0.0) && press_gain(0.02) > press_gain(0.15));
    }

    /// The thud of the video: about 8 dB down after 0.5 s and 16 dB down after 1 s.
    #[test]
    fn the_thud_decays_like_the_video() {
        let out = pressed(0.0);
        let at = |s: f32| rms(&out[(s * FS) as usize..][..4800]);
        let half = db(at(0.5) / at(0.0));
        let one = db(at(1.0) / at(0.0));
        assert!((-14.0..-5.0).contains(&half), "{half}");
        assert!((-21.0..-10.0).contains(&one), "{one}");
    }

    #[test]
    fn a_release_is_a_short_burst_that_ends_the_thud() {
        let mut v = Video::new(FS, 7);
        v.release();
        let burst = render(&mut v, 7200);
        let under = db(peak(&burst) / peak(&pressed(0.0)));
        assert!((-38.0..-26.0).contains(&under), "{under}");

        let mut v = Video::new(FS, 7);
        v.press(0.0);
        let thud = rms(&render(&mut v, 4800));
        render(&mut v, 43_200);
        v.release();
        let after = render(&mut v, 48_000)[24_000..].to_vec();
        assert!(db(rms(&after) / thud) < -50.0);
    }

    #[test]
    fn it_is_deterministic_bounded_and_falls_silent() {
        let run = || {
            let mut v = Video::new(FS, 3);
            v.press(0.0);
            let mut out = render(&mut v, 24_000);
            v.release();
            out.extend(render(&mut v, 480_000));
            (out, v.sounding())
        };
        let (out, sounding) = run();
        assert!(out.iter().flatten().all(|y| y.is_finite() && y.abs() < 0.5));
        assert!(!sounding);
        assert_eq!(out, run().0);
        let mut v = Video::new(FS, 3);
        v.press(0.0);
        v.silence();
        assert_eq!(peak(&render(&mut v, 4800)), 0.0);
    }
}
