//! The voice that plays one sound of the video voicing: its decaying partials and its noise
//! bands. Fixed size: no allocation, lock or I/O once built.

use super::super::noise::Rng;

/// Room for the largest table sound.
pub(super) const MAX_PARTIALS: usize = 160;
pub(super) const MAX_BANDS: usize = 19;
/// Instants at which a noise band has its levels.
pub(super) const POINTS: usize = 7;

/// One sound of the table, for one of the two channels (mid or side).
pub(super) struct Sound {
    /// `(frequency Hz, time to -60 dB s, amplitude, phase)`: a partial is
    /// `amplitude * sin(2 pi f t + phase)`, decaying.
    pub partials: &'static [(f32, f32, f32, f32)],
    /// `(third-octave centre Hz, RMS at each instant)`.
    pub bands: &'static [(f32, [f32; POINTS])],
}

/// Factor per sample that falls 60 dB in `t60_s`.
pub(super) fn decay(t60_s: f32, sample_rate: f32) -> f32 {
    (-6.907_755 / (t60_s * sample_rate)).exp()
}

/// Band-pass stages of a noise band and the Q of each: together they pass a third octave.
/// EMPIRICAL: the filters `tools/pedal_noise_model.py` fits the band levels through.
const STAGES: usize = 4;
const STAGE_Q: f32 = 2.35;

/// Low pass over a voice's noise: sixth order Butterworth. EMPIRICAL: the recording falls about
/// 30 dB from 2.5 to 4 kHz, which the bands alone smear into hiss.
const LOWPASS_HZ: f32 = 2800.0;
const LOWPASS_Q: [f32; 3] = [0.5176, std::f32::consts::FRAC_1_SQRT_2, 1.9319];

/// One low-pass biquad.
#[derive(Debug, Clone, Copy, Default)]
struct Low {
    b0: f32,
    a1: f32,
    a2: f32,
    s: [f32; 2],
}

impl Low {
    fn new(q: f32, sample_rate: f32) -> Self {
        let w = std::f32::consts::TAU * LOWPASS_HZ.min(0.45 * sample_rate) / sample_rate;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 - w.cos()) / (2.0 * a0),
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            s: [0.0; 2],
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.s[0];
        self.s[0] = self.s[1] + 2.0 * self.b0 * x - self.a1 * y;
        self.s[1] = self.b0 * x - self.a2 * y;
        if self.s[0].abs() < 1e-20 {
            self.s = [0.0; 2];
        }
        y
    }
}

/// The partials of a strike rise over this long (raised cosine), as in the fit: they start mid
/// swing and would click.
const RISE_S: f32 = 0.003;

/// One decaying sinusoid as a two-pole resonator.
#[derive(Debug, Clone, Copy, Default)]
struct Partial {
    cos: f32,
    free: f32,
    a1: f32,
    a2: f32,
    /// What a strike adds to the sample about to play and to the one before it.
    now: f32,
    before: f32,
    y1: f32,
    y2: f32,
}

impl Partial {
    fn new((hz, t60, amp, phase): (f32, f32, f32, f32), sample_rate: f32) -> Self {
        let w = std::f32::consts::TAU * hz.min(0.45 * sample_rate) / sample_rate;
        let r = decay(t60, sample_rate);
        let mut p = Self {
            cos: w.cos(),
            free: r,
            now: amp * phase.sin(),
            before: amp * (phase - w).sin() / r,
            ..Self::default()
        };
        p.set_radius(r);
        p
    }

    fn set_radius(&mut self, r: f32) {
        self.a1 = 2.0 * r * self.cos;
        self.a2 = -r * r;
    }
}

/// Equal band-pass biquads (0 dB at the centre).
#[derive(Debug, Clone, Copy, Default)]
struct Pass {
    b0: f32,
    a1: f32,
    a2: f32,
    s: [[f32; 2]; STAGES],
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
            s: [[0.0; 2]; STAGES],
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

/// One noise band of a sound.
#[derive(Debug, Clone, Copy)]
struct Band {
    rng: Rng,
    pass: Pass,
    /// White noise level that gives RMS 1 out of the filter.
    feed: f32,
    /// RMS at the start and its factor per sample between two instants.
    start: f32,
    step: [f32; POINTS - 1],
    level: f32,
}

/// The resonators and noise bands that play one [`Sound`].
#[derive(Debug, Clone)]
pub(super) struct Voice {
    partials: [Partial; MAX_PARTIALS],
    partial_count: usize,
    bands: [Band; MAX_BANDS],
    band_count: usize,
    low: [Low; 3],
    /// Samples the low pass still rings after the last band ended.
    low_tail: u32,
    /// Sample at which each segment of the noise envelopes ends.
    ends: [u32; POINTS - 1],
    age: u32,
    segment: usize,
    /// Extra decay of the noise while the dampers are down.
    damping: f32,
    /// Rise of the partials since the strike, `0..=1`, and its step per sample.
    rise: f32,
    rise_step: f32,
    /// The jump a strike over a ringing voice made, taken out as the rise goes on. Zero for a
    /// fresh strike, whose partials rise instead.
    jump: f32,
    awake: bool,
}

impl Voice {
    pub(super) fn new(
        sound: &Sound,
        breakpoints: [f32; POINTS],
        sample_rate: f32,
        seed: u32,
    ) -> Self {
        let mut partials = [Partial::default(); MAX_PARTIALS];
        for (p, &spec) in partials.iter_mut().zip(sound.partials) {
            *p = Partial::new(spec, sample_rate);
        }
        let ends = std::array::from_fn(|i| (breakpoints[i + 1] * sample_rate) as u32);
        let silent = Band {
            rng: Rng::new(seed),
            pass: Pass::default(),
            feed: 0.0,
            start: 0.0,
            step: [1.0; POINTS - 1],
            level: 0.0,
        };
        let mut bands = [silent; MAX_BANDS];
        for (i, (b, &(hz, levels))) in bands.iter_mut().zip(sound.bands).enumerate() {
            let pass = Pass::new(hz, sample_rate);
            let levels = levels.map(|v| v.max(1e-9));
            *b = Band {
                rng: Rng::new(seed.wrapping_add((i as u32 + 1).wrapping_mul(0x9E37_79B9))),
                pass,
                // Uniform noise in [-1, 1] has a mean square of 1/3.
                feed: (3.0 / pass.energy(hz, sample_rate)).sqrt(),
                start: levels[0],
                step: std::array::from_fn(|s| {
                    let frames = (breakpoints[s + 1] - breakpoints[s]) * sample_rate;
                    (levels[s + 1] / levels[s]).powf(1.0 / frames)
                }),
                level: 0.0,
            };
        }
        Self {
            partials,
            partial_count: sound.partials.len().min(MAX_PARTIALS),
            bands,
            band_count: sound.bands.len().min(MAX_BANDS),
            low: LOWPASS_Q.map(|q| Low::new(q, sample_rate)),
            low_tail: 0,
            ends,
            age: 0,
            segment: 0,
            damping: 1.0,
            rise: 1.0,
            rise_step: 1.0 / (RISE_S * sample_rate),
            jump: 0.0,
            awake: false,
        }
    }

    pub(super) fn awake(&self) -> bool {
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
            b.pass.s = [[0.0; 2]; STAGES];
            b.level = 0.0;
        }
        for low in &mut self.low {
            low.s = [0.0; 2];
        }
        self.awake = false;
    }

    /// Plays the sound at `gain`, over what still rings of it.
    pub(super) fn strike(&mut self, gain: f32) {
        if gain <= 0.0 {
            return;
        }
        self.damping = 1.0;
        let mut jump = 0.0;
        for p in &mut self.partials[..self.partial_count] {
            p.set_radius(p.free);
            p.y1 += gain * p.now;
            p.y2 += gain * p.before;
            jump += gain * p.now;
        }
        self.jump = if self.awake { jump } else { 0.0 };
        self.rise = 0.0;
        for b in &mut self.bands[..self.band_count] {
            b.level = gain * b.start;
        }
        self.age = 0;
        self.segment = 0;
        self.awake = true;
    }

    /// The dampers are back: everything falls at least as fast as `damping` per sample.
    pub(super) fn damp(&mut self, damping: f32) {
        self.damping = damping;
        for p in &mut self.partials[..self.partial_count] {
            p.set_radius(p.free.min(damping));
        }
    }

    /// One sample. `noise_scale` keeps the noise level the same at every sample rate.
    #[inline]
    pub(super) fn next(&mut self, noise_scale: f32) -> f32 {
        if !self.awake {
            return 0.0;
        }
        let mut y = 0.0f32;
        let mut ringing = false;
        for p in &mut self.partials[..self.partial_count] {
            y += p.y1;
            let mut next = p.a1 * p.y1 + p.a2 * p.y2;
            if next.abs() < 1e-12 {
                next = 0.0;
            }
            p.y2 = p.y1;
            p.y1 = next;
            ringing |= p.y1.abs() > 1e-6 || p.y2.abs() > 1e-6;
        }
        if self.rise < 1.0 {
            let w = 0.5 - 0.5 * (std::f32::consts::PI * self.rise).cos();
            y = if self.jump == 0.0 {
                y * w
            } else {
                y - self.jump * (1.0 - w)
            };
            self.rise = (self.rise + self.rise_step).min(1.0);
        }
        // Past the last instant the last slope carries on.
        while self.segment < POINTS - 2 && self.age >= self.ends[self.segment] {
            self.segment += 1;
        }
        self.age = self.age.saturating_add(1);
        let mut noise = 0.0f32;
        for b in &mut self.bands[..self.band_count] {
            if b.level > 0.0 {
                let white = b.rng.bipolar() * noise_scale;
                noise += b.pass.process(white * b.feed * b.level);
                b.level *= b.step[self.segment] * self.damping;
                if b.level < 1e-7 {
                    b.level = 0.0;
                } else {
                    ringing = true;
                    self.low_tail = 2048;
                }
            }
        }
        for low in &mut self.low {
            noise = low.process(noise);
        }
        y += noise;
        ringing |= self.low_tail > 0;
        self.low_tail = self.low_tail.saturating_sub(1);
        self.awake = ringing;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;
    const TIMES: [f32; POINTS] = [0.0, 0.02, 0.06, 0.15, 0.4, 1.0, 3.0];

    const TONE: Sound = Sound {
        partials: &[(100.0, 2.0, 0.5, 1.0)],
        bands: &[],
    };
    const HISS: Sound = Sound {
        partials: &[],
        bands: &[(1000.0, [0.1, 0.1, 0.1, 0.1, 0.01, 0.001, 0.000_001])],
    };

    fn run(v: &mut Voice, n: usize) -> Vec<f32> {
        (0..n).map(|_| v.next(1.0)).collect()
    }

    #[test]
    fn a_strike_does_not_click() {
        let mut v = Voice::new(&TONE, TIMES, FS, 1);
        v.strike(1.0);
        let first = run(&mut v, 4800);
        assert_eq!(first[0], 0.0);
        let smooth = |x: &[f32]| x.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02);
        assert!(smooth(&first));
        // Again while it rings.
        let last = first[first.len() - 1];
        v.strike(1.0);
        let again = run(&mut v, 480);
        assert!((again[0] - last).abs() < 0.02 && smooth(&again));
    }

    #[test]
    fn a_partial_starts_at_its_phase_and_decays() {
        let mut v = Voice::new(&TONE, TIMES, FS, 1);
        v.strike(1.0);
        let out = run(&mut v, 48_000);
        for n in [200usize, 1000, 4000] {
            let t = n as f32 / FS;
            let want =
                0.5 * 10f32.powf(-3.0 * t / 2.0) * (std::f32::consts::TAU * 100.0 * t + 1.0).sin();
            assert!((out[n] - want).abs() < 2e-3, "{n}: {} {want}", out[n]);
        }
    }

    #[test]
    fn a_noise_band_follows_its_levels() {
        let mut v = Voice::new(&HISS, TIMES, FS, 1);
        v.strike(1.0);
        let out = run(&mut v, 96_000);
        let rms = |a: usize, b: usize| {
            (out[a..b].iter().map(|y| y * y).sum::<f32>() / (b - a) as f32).sqrt()
        };
        assert!((rms(1000, 7000) / 0.1 - 1.0).abs() < 0.25);
        assert!(rms(46_000, 50_000) < 0.002);
        assert!(rms(90_000, 96_000) < 0.000_1);
    }

    #[test]
    fn damping_and_silence_end_it() {
        let mut v = Voice::new(&TONE, TIMES, FS, 1);
        v.strike(0.0);
        assert!(!v.awake());
        v.strike(1.0);
        v.damp(decay(0.1, FS));
        run(&mut v, 24_000);
        assert!(!v.awake());
        v.strike(1.0);
        v.silence();
        assert_eq!(v.next(1.0), 0.0);
    }
}
