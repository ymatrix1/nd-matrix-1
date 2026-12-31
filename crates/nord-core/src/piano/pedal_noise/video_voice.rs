//! The voice that plays one sound of the video voicing: its decaying partials and its noise
//! bands. Fixed size: no allocation, lock or I/O once built.

use super::super::noise::Rng;

#[path = "video_filter.rs"]
mod filter;

use filter::{Low, Pass, LOWPASS_Q, STAGES};

/// Room for the largest table sound. EMPIRICAL: what the fit writes, 160 mid partials (`SIZES` in
/// `tools/pedal_noise_fit.py`) and 19 noise bands (`BAND_CENTRES` in `tools/pedal_noise_model.py`);
/// checked by `every_table_sound_fits_its_voice`.
pub(super) const MAX_PARTIALS: usize = 160;
pub(super) const MAX_BANDS: usize = 19;
/// Instants at which a noise band has its levels. EMPIRICAL: the `BREAKPOINTS` the fit writes
/// (`tools/pedal_noise_model.py`).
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

/// The partials of a strike rise over this long (raised cosine), as in the fit: they start mid
/// swing and would click.
///
/// ASSUMED: 3 ms, the value the fit uses (`RISE_S` in `tools/pedal_noise_model.py`), short
/// against the strike and long enough to remove the step. A rise measured on a line recording
/// would confirm it.
const RISE_S: f32 = 0.003;

/// Gain of the rise at `rise`, `0..=1`.
fn rise_gain(rise: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::PI * rise).cos()
}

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

/// [`Pass::energy`] of every band centre seen so far: the sounds share their centres and the
/// energy takes many filter steps, so building the voices of one rate computes each only once.
#[derive(Default)]
pub(super) struct Energies(Vec<(f32, f32)>);

impl Energies {
    fn of(&mut self, pass: Pass, hz: f32, sample_rate: f32) -> f32 {
        if let Some(&(_, energy)) = self.0.iter().find(|(seen, _)| *seen == hz) {
            return energy;
        }
        let energy = pass.energy(hz, sample_rate);
        self.0.push((hz, energy));
        energy
    }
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
        energies: &mut Energies,
    ) -> Self {
        let mut partials = [Partial::default(); MAX_PARTIALS];
        for (p, &spec) in partials.iter_mut().zip(sound.partials) {
            *p = Partial::new(spec, sample_rate);
        }
        let ends = std::array::from_fn(|i| (breakpoints[i + 1] * sample_rate) as u32);
        let silent = Band {
            rng: Rng::new(0),
            pass: Pass::default(),
            feed: 0.0,
            start: 0.0,
            step: [1.0; POINTS - 1],
            level: 0.0,
        };
        let mut bands = [silent; MAX_BANDS];
        for (b, &(hz, levels)) in bands.iter_mut().zip(sound.bands) {
            let pass = Pass::new(hz, sample_rate);
            let levels = levels.map(|v| v.max(1e-9));
            *b = Band {
                rng: Rng::new(0),
                pass,
                // Uniform noise in [-1, 1] has a mean square of 1/3.
                feed: (3.0 / energies.of(pass, hz, sample_rate)).sqrt(),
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

    /// Puts a built voice back to its unplayed state with the noise of `seed`. Plain writes: no
    /// allocation, safe on the audio thread.
    pub(super) fn reset(&mut self, seed: u32) {
        for p in &mut self.partials {
            p.set_radius(p.free);
            p.y1 = 0.0;
            p.y2 = 0.0;
        }
        for (i, b) in self.bands.iter_mut().enumerate() {
            // Each band in use has its own noise.
            let own = if i < self.band_count {
                (i as u32 + 1).wrapping_mul(0x9E37_79B9)
            } else {
                0
            };
            b.rng = Rng::new(seed.wrapping_add(own));
            b.pass.s = [[0.0; 2]; STAGES];
            b.level = 0.0;
        }
        for low in &mut self.low {
            low.s = [0.0; 2];
        }
        self.low_tail = 0;
        self.age = 0;
        self.segment = 0;
        self.damping = 1.0;
        self.rise = 1.0;
        self.jump = 0.0;
        self.awake = false;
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
        // A strike during the rise of the last one: what that rise still holds back stays held.
        let mut jump = 0.0;
        if self.awake && self.rise < 1.0 {
            let left = 1.0 - rise_gain(self.rise);
            jump = left
                * if self.jump == 0.0 {
                    self.partials[..self.partial_count]
                        .iter()
                        .map(|p| p.y1)
                        .sum()
                } else {
                    self.jump
                };
        }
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

    /// One sample. The noise level is the same at every sample rate: `feed` was measured
    /// through the filter at this rate.
    #[inline]
    pub(super) fn next(&mut self) -> f32 {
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
            let w = rise_gain(self.rise);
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
                let white = b.rng.bipolar();
                noise += b.pass.process(white * b.feed * b.level);
                b.level *= b.step[self.segment] * self.damping;
                // Quiet now, but kept while a later stretch of its envelope brings it up.
                let rises = || {
                    b.step[self.segment..]
                        .iter()
                        .any(|&s| s * self.damping > 1.0)
                };
                if b.level < 1e-7 && !rises() {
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

    fn voice(sound: &Sound) -> Voice {
        let mut v = Voice::new(sound, TIMES, FS, &mut Energies::default());
        v.reset(1);
        v
    }

    fn run(v: &mut Voice, n: usize) -> Vec<f32> {
        (0..n).map(|_| v.next()).collect()
    }

    #[test]
    fn a_strike_does_not_click() {
        let mut v = voice(&TONE);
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
        let mut v = voice(&TONE);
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
        let mut v = voice(&HISS);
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
        let mut v = voice(&TONE);
        v.strike(0.0);
        assert!(!v.awake());
        v.strike(1.0);
        v.damp(decay(0.1, FS));
        run(&mut v, 24_000);
        assert!(!v.awake());
        v.strike(1.0);
        v.silence();
        assert_eq!(v.next(), 0.0);
    }

    #[test]
    fn a_reset_voice_is_a_fresh_one() {
        for sound in [&TONE, &HISS] {
            let fresh = voice(sound);
            let mut used = voice(sound);
            used.strike(1.0);
            run(&mut used, 4800);
            used.damp(decay(0.1, FS));
            used.strike(0.5);
            run(&mut used, 10);
            used.reset(1);
            assert_eq!(format!("{used:?}"), format!("{fresh:?}"));
        }
    }

    #[test]
    fn a_strike_during_the_rise_does_not_click() {
        let mut v = voice(&TONE);
        v.strike(1.0);
        let first = run(&mut v, 48);
        v.strike(0.5);
        let again = run(&mut v, 480);
        assert!(
            (again[0] - first[47]).abs() < 0.02,
            "{} {}",
            again[0],
            first[47]
        );
        assert!(again.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
    }

    #[test]
    fn a_band_that_starts_quiet_still_rises() {
        const LATE: Sound = Sound {
            partials: &[],
            bands: &[(1000.0, [1e-7, 1e-7, 0.01, 0.01, 0.001, 0.000_1, 0.000_001])],
        };
        let mut v = voice(&LATE);
        v.strike(0.5);
        let out = run(&mut v, 7200);
        assert!(out[4800..].iter().any(|y| y.abs() > 1e-3));
    }
}
