//! The damper pedal of the video voicing: four sounds of [`table`] (a hard, a medium and a soft
//! press and a release), chosen by how fast the pedal moved.
//!
//! EMPIRICAL: derived with `tools/pedal_noise_fit.py` from the audio of two Stage 4 Triple Pedal 2
//! videos that play the same samples. The one with the pedal meter on screen tells the sounds
//! apart and holds the long tail and the soft press; the other, a cleaner line recording, gives
//! the tone and level of the hard press, the medium press and the release. The level against a
//! note comes from a phone video of a third Stage 4. Sources, method, fit error and limits:
//! `docs/research/piano-pedal-noise-compare.md` s5.
//!
//! Each sound has a mid and a side part, so left and right differ as recorded. The pedal's own
//! mechanics are not modelled. Fixed size: no allocation, lock or I/O.

#[path = "video_table.rs"]
mod table;

use super::noise::Rng;
/// Room for the largest table sound.
const MAX_PARTIALS: usize = 48;
const MAX_BANDS: usize = 32;

/// One sound of the table, for one of the two channels (mid or side).
struct Sound {
    /// Time the sound takes to rise from silence.
    rise_s: f32,
    /// `(frequency Hz, time to -60 dB s, amplitude)`.
    partials: &'static [(f32, f32, f32)],
    /// `(third-octave centre Hz, RMS at the start, time to -60 dB s)`.
    bands: &'static [(f32, f32, f32)],
}

/// Output scale from the recording's units, set so that the hard press has the RMS against a
/// velocity-80 D3 F3 A3 chord on the factory White Grand that the thud has against the chord of the
/// phone video. EMPIRICAL, the chord's velocity and notes unknown.
const VIDEO_LEVEL: f32 = 0.15;

/// Press travel up to which the hard sound plays alone, at which the medium one does, and from
/// which the soft one does, with a crossfade between neighbours. EMPIRICAL ends: the meter video's
/// loud presses take under one video frame (33 ms) and a foot press of the phone video, about
/// 0.15 s, gives the soft sound's lines (130, 261, 276 Hz). ASSUMED: the travel of the medium
/// sound, heard in a video that does not show the pedal.
const HARD_PRESS_S: f32 = 0.033;
const MEDIUM_PRESS_S: f32 = 0.09;
const SOFT_PRESS_S: f32 = 0.15;

/// `(travel s, dB)` of a release. EMPIRICAL from the demo's side channel: full for releases of
/// about 80 ms or less, about 15 dB under at 0.14 s, silent from 0.25 s.
const RELEASE_LAW: [(f32, f32); 2] = [(0.08, 0.0), (0.14, -15.0)];
const RELEASE_SILENT_S: f32 = 0.25;

/// Time to -60 dB of a press once the dampers are back. ASSUMED.
const DAMPED_T60_S: f32 = 0.25;

/// Q of each of the two band-pass stages of a noise band: together they pass a third octave.
const STAGE_Q: f32 = 2.78;

/// Gains of the hard, medium and soft sound for a press that travelled `travel_s` seconds.
fn press_gains(travel_s: f32) -> [f32; 3] {
    let share = |from: f32, to: f32| ((travel_s - from) / (to - from)).clamp(0.0, 1.0);
    let past_hard = share(HARD_PRESS_S, MEDIUM_PRESS_S);
    let past_medium = share(MEDIUM_PRESS_S, SOFT_PRESS_S);
    [1.0 - past_hard, past_hard - past_medium, past_medium]
}

/// Gain of a release that travelled `travel_s` seconds.
fn release_gain(travel_s: f32) -> f32 {
    let [(full_s, full_db), (low_s, low_db)] = RELEASE_LAW;
    if travel_s >= RELEASE_SILENT_S {
        return 0.0;
    }
    let share = ((travel_s - full_s) / (low_s - full_s)).clamp(0.0, 1.0);
    10.0f32.powf((full_db + share * (low_db - full_db)) / 20.0)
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

/// One noise band of a sound.
#[derive(Debug, Clone, Copy)]
struct Band {
    rng: Rng,
    pass: Pass,
    /// Level of the white noise that gives the table's RMS out of the filter.
    feed: f32,
    decay: f32,
    level: f32,
}

/// The resonators and noise bands that play one [`Sound`].
#[derive(Debug, Clone)]
struct Voice {
    partials: [Partial; MAX_PARTIALS],
    partial_count: usize,
    bands: [Band; MAX_BANDS],
    band_count: usize,
    rise: f32,
    ramp: f32,
    /// Extra decay of the noise while the dampers are down.
    damping: f32,
    awake: bool,
}

impl Voice {
    fn new(sound: &Sound, sample_rate: f32, seed: u32) -> Self {
        let mut partials = [Partial::default(); MAX_PARTIALS];
        for (i, (p, &(hz, t60, amp))) in partials.iter_mut().zip(sound.partials).enumerate() {
            let w = std::f32::consts::TAU * hz.min(0.45 * sample_rate) / sample_rate;
            let r = decay(t60, sample_rate);
            // Every second partial inverted, as in the fit.
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            *p = Partial {
                cos: w.cos(),
                free: r,
                drive: sign * amp * r * w.sin(),
                ..Partial::default()
            };
            p.set_radius(r);
        }
        let silent = Band {
            rng: Rng::new(seed),
            pass: Pass::default(),
            feed: 0.0,
            decay: 0.0,
            level: 0.0,
        };
        let mut bands = [silent; MAX_BANDS];
        for (i, (b, &(hz, rms, t60))) in bands.iter_mut().zip(sound.bands).enumerate() {
            let pass = Pass::new(hz, sample_rate);
            *b = Band {
                rng: Rng::new(seed.wrapping_add((i as u32 + 1).wrapping_mul(0x9E37_79B9))),
                pass,
                // Uniform noise in [-1, 1] has a mean square of 1/3.
                feed: rms * (3.0 / pass.energy(hz, sample_rate)).sqrt(),
                decay: decay(t60, sample_rate),
                level: 0.0,
            };
        }
        Self {
            partials,
            partial_count: sound.partials.len().min(MAX_PARTIALS),
            bands,
            band_count: sound.bands.len().min(MAX_BANDS),
            rise: 1.0 / (sound.rise_s * sample_rate).max(1.0),
            ramp: 0.0,
            damping: 1.0,
            awake: false,
        }
    }

    fn silence(&mut self) {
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

    fn strike(&mut self, gain: f32) {
        if gain <= 0.0 {
            return;
        }
        // A voice still ringing keeps its level: only a fresh one rises.
        if !self.awake {
            self.ramp = 0.0;
        }
        self.damping = 1.0;
        for p in &mut self.partials[..self.partial_count] {
            p.set_radius(p.free);
            // An impulse into the resonator.
            let y = p.a1 * p.y1 + p.a2 * p.y2 + p.drive * gain;
            p.y2 = p.y1;
            p.y1 = y;
        }
        for b in &mut self.bands[..self.band_count] {
            b.level = gain;
        }
        self.awake = true;
    }

    fn damp(&mut self, damping: f32) {
        self.damping = damping;
        for p in &mut self.partials[..self.partial_count] {
            p.set_radius(p.free.min(damping));
        }
    }

    #[inline]
    fn next(&mut self, noise_scale: f32) -> f32 {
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
        for b in &mut self.bands[..self.band_count] {
            if b.level > 0.0 {
                let white = b.rng.bipolar() * noise_scale;
                y += b.pass.process(white * b.feed * b.level);
                b.level *= b.decay * self.damping;
                if b.level < 1e-4 {
                    b.level = 0.0;
                } else {
                    ringing = true;
                }
            }
        }
        self.ramp = (self.ramp + self.rise).min(1.0);
        self.awake = ringing;
        y * self.ramp
    }
}

/// Order of the sounds in [`Video::voices`].
const HARD: usize = 0;
const MEDIUM: usize = 1;
const SOFT: usize = 2;
const RELEASE: usize = 3;
/// The sounds a press plays.
const PRESSES: [usize; 3] = [HARD, MEDIUM, SOFT];

/// State of the video voicing's damper pedal.
#[derive(Debug, Clone)]
pub(super) struct Video {
    sample_rate: f32,
    /// Mid and side voice of each sound.
    voices: [[Voice; 2]; 4],
}

impl Video {
    pub(super) fn new(sample_rate: f32, seed: u32) -> Self {
        let sounds = [
            [&table::HARD_MID, &table::HARD_SIDE],
            [&table::MEDIUM_MID, &table::MEDIUM_SIDE],
            [&table::SOFT_MID, &table::SOFT_SIDE],
            [&table::RELEASE_MID, &table::RELEASE_SIDE],
        ];
        let voices = std::array::from_fn(|event| {
            std::array::from_fn(|side| {
                let word = (2 * event + side + 1) as u32;
                let seed = seed.wrapping_add(word.wrapping_mul(0x6C07_8965));
                Voice::new(sounds[event][side], sample_rate, seed)
            })
        });
        Self {
            sample_rate,
            voices,
        }
    }

    pub(super) fn sounding(&self) -> bool {
        self.voices.iter().flatten().any(|v| v.awake)
    }

    /// Stops all sound at once.
    pub(super) fn silence(&mut self) {
        self.voices.iter_mut().flatten().for_each(Voice::silence);
    }

    /// Pedal down after `travel_s` seconds of travel: the dampers leave the strings.
    pub(super) fn press(&mut self, travel_s: f32) {
        for (event, gain) in PRESSES.into_iter().zip(press_gains(travel_s)) {
            self.voices[event].iter_mut().for_each(|v| v.strike(gain));
        }
    }

    /// Pedal up after `travel_s` seconds: the presses are damped and a quick pedal is heard.
    pub(super) fn release(&mut self, travel_s: f32) {
        let damping = decay(DAMPED_T60_S, self.sample_rate);
        for event in PRESSES {
            self.voices[event].iter_mut().for_each(|v| v.damp(damping));
        }
        let gain = release_gain(travel_s);
        self.voices[RELEASE].iter_mut().for_each(|v| v.strike(gain));
    }

    /// One stereo frame. `noise_scale` keeps the noise level the same at every sample rate.
    #[inline]
    pub(super) fn next_frame(&mut self, noise_scale: f32) -> [f32; 2] {
        let (mut mid, mut side) = (0.0f32, 0.0f32);
        for [m, s] in &mut self.voices {
            mid += m.next(noise_scale);
            side += s.next(noise_scale);
        }
        [(mid + side) * VIDEO_LEVEL, (mid - side) * VIDEO_LEVEL]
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

    fn db_rms(x: &[[f32; 2]]) -> f32 {
        let sum: f32 = x.iter().flatten().map(|y| y * y).sum();
        10.0 * (sum / (2 * x.len()) as f32).log10()
    }

    fn pressed(travel_s: f32) -> Vec<[f32; 2]> {
        let mut v = Video::new(FS, 7);
        v.press(travel_s);
        render(&mut v, 72_000)
    }

    fn released(travel_s: f32) -> Vec<[f32; 2]> {
        let mut v = Video::new(FS, 7);
        v.release(travel_s);
        render(&mut v, 24_000)
    }

    #[test]
    fn a_slow_press_is_another_far_quieter_sound() {
        let under = 20.0 * (peak(&pressed(1.0)) / peak(&pressed(0.0))).log10();
        assert!((-38.0..-18.0).contains(&under), "{under}");
        assert_eq!(press_gains(0.0), [1.0, 0.0, 0.0]);
        assert_eq!(press_gains(MEDIUM_PRESS_S), [0.0, 1.0, 0.0]);
        assert_eq!(press_gains(0.2), [0.0, 0.0, 1.0]);
        let [hard, medium, soft] = press_gains(0.06);
        assert!(hard > 0.0 && medium > 0.0 && soft == 0.0);
    }

    #[test]
    fn a_medium_press_sits_between_the_hard_and_the_soft_one() {
        let level = |travel| peak(&pressed(travel));
        assert!(level(0.0) > level(MEDIUM_PRESS_S));
        assert!(level(MEDIUM_PRESS_S) > level(1.0));
    }

    #[test]
    fn only_a_quick_release_is_heard() {
        assert_eq!(release_gain(0.0), 1.0);
        assert!((20.0 * release_gain(0.14).log10() + 15.0).abs() < 0.01);
        assert!(release_gain(0.1) > release_gain(0.14));
        assert_eq!(release_gain(0.3), 0.0);
        let under = 20.0 * (peak(&released(0.0)) / peak(&pressed(0.0))).log10();
        assert!((-14.0..-4.0).contains(&under), "{under}");
        assert_eq!(peak(&released(0.5)), 0.0);
    }

    #[test]
    fn the_sounds_are_stereo_and_rise_from_silence() {
        for out in [pressed(0.0), pressed(1.0), released(0.0)] {
            let differ = out.iter().filter(|[l, r]| l != r).count();
            assert!(differ > out.len() / 4);
            assert!(peak(&out[..24]) < 0.3 * peak(&out));
        }
    }

    /// The recorded hard press falls about 14 dB in the second after its attack.
    #[test]
    fn the_hard_press_rings() {
        let out = pressed(0.0);
        let fall = db_rms(&out[48_000..52_800]) - db_rms(&out[2_400..7_200]);
        assert!((-20.0..-4.0).contains(&fall), "{fall}");
    }

    #[test]
    fn noise_bands_come_out_at_the_table_level() {
        let hz = 1000.0;
        let pass = Pass::new(hz, FS);
        let feed = 0.5 * (3.0 / pass.energy(hz, FS)).sqrt();
        let (mut band, mut rng) = (pass, Rng::new(5));
        let out: Vec<[f32; 2]> = (0..96_000)
            .map(|_| [band.process(rng.bipolar() * feed); 2])
            .collect();
        assert!((db_rms(&out) - 20.0 * 0.5f32.log10()).abs() < 0.7);
    }

    #[test]
    fn a_release_ends_the_ring_of_a_press() {
        let mut v = Video::new(FS, 7);
        v.press(0.0);
        let thud = db_rms(&render(&mut v, 4800));
        v.release(1.0);
        let after = render(&mut v, 48_000);
        assert!(db_rms(&after[14_400..19_200]) < thud - 45.0);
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
        assert!(out.iter().flatten().all(|y| y.is_finite() && y.abs() < 0.5));
        assert!(!sounding);
        assert_eq!(out, run().0);
        let mut v = Video::new(FS, 3);
        v.press(0.0);
        v.silence();
        assert_eq!(peak(&render(&mut v, 4800)), 0.0);
    }

    #[test]
    fn every_table_sound_fits_its_voice() {
        for sound in [
            &table::HARD_MID,
            &table::HARD_SIDE,
            &table::MEDIUM_MID,
            &table::MEDIUM_SIDE,
            &table::SOFT_MID,
            &table::SOFT_SIDE,
            &table::RELEASE_MID,
            &table::RELEASE_SIDE,
        ] {
            assert!(sound.partials.len() <= MAX_PARTIALS && sound.bands.len() <= MAX_BANDS);
            assert!((0.0..0.2).contains(&sound.rise_s));
        }
    }
}
