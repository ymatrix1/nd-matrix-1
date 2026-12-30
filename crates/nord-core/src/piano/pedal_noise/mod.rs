//! Modelled mechanical noise of the piano pedals (the default since D1424, chosen by ear).
//!
//! The instrument plays a recording from a `.npdl` companion file that we do not have
//! (`docs/research/piano-pedal-noise-resonance.md`), so nothing here is firmware. It is a
//! synthesis from published methods, ASSUMED throughout and judged by ear:
//! `docs/research/piano-pedal-noise-synthesis.md`.
//!
//! Each movement feeds three layers: a knock into a modal body ([`bank`]), a felt rustle of
//! band-limited noise, decorrelated between the two channels, and a short stop click. Pedal down
//! also leaves a quiet low rumble while the dampers stay up, and a send into the freed strings.
//! Everything is fixed-size: no allocation, lock or I/O, and one seed gives one rendering.
//!
//! The default video voicing replaces the damper pedal part with [`video`]. Its voices are built
//! with every model, so switching the voicing on the audio thread only resets them.

mod bank;
mod event;
mod noise;
mod speed;
mod video;
mod voicing;

use bank::{Bank, MODES};
use event::{Event, Kind, KINDS};
use noise::{Band, Rng};
use speed::Travel;
use video::Video;
pub(super) use voicing::Voicing;

/// Output scale of the whole model.
/// ASSUMED: chosen so that a fast pedal-down renders at about the RMS of the filtered-noise thump
/// it replaced on the factory White Grand program (itself not measured on the instrument); the
/// owner approved the result by ear (`docs/research/piano-pedal-noise-synthesis.md`).
const LEVEL: f32 = 0.022;

/// ASSUMED rumble of the freed strings and board after pedal down: level against the knock and
/// time to -60 dB. A sample library's pedal down rings for seconds at about 77 Hz (same note).
const RUMBLE_LEVEL: f32 = 0.10;
const RUMBLE_T60_S: f32 = 3.0;
/// How fast the landing dampers end the rumble.
const RUMBLE_DAMPED_T60_S: f32 = 0.15;

/// Send into the string resonators, ASSUMED close to the older brush excitation.
const STRING_SEND: f32 = 0.012;

/// Noise bands in Hz (felt, stop click, rumble, string send).
/// ASSUMED: felt and click under the roughly 2 kHz limit of action noise, rumble around the
/// 77 Hz centroid quoted for a sampled pedal down, strings in their strong range.
const RUSTLE_BAND_HZ: (f32, f32) = (350.0, 1800.0);
const CLICK_BAND_HZ: (f32, f32) = (900.0, 2400.0);
const RUMBLE_BAND_HZ: (f32, f32) = (45.0, 95.0);
const STRING_BAND_HZ: (f32, f32) = (100.0, 1200.0);

/// ASSUMED mix: felt level, make-up for the little noise the narrow rumble band passes, and how
/// far from the centre a click may land (fraction of the half stereo field).
const RUSTLE_GAIN: f32 = 0.30;
const RUMBLE_MAKEUP: f32 = 4.0;
const CLICK_PAN_SPREAD: f32 = 0.6;

/// Sample rate the noise gains were set at. White noise spreads over the whole band, so its draws
/// scale with `sqrt(rate / this)` to keep the level in a fixed band the same at every rate.
const NOISE_REFERENCE_HZ: f32 = 48_000.0;

/// Seed of the first piano layer; the second takes [`SECOND_LAYER_SEED`] so that A and B do not add
/// up sample for sample. ASSUMED: any two different words.
pub(super) const FIRST_LAYER_SEED: u32 = 0x5EDA_1A7E;
pub(crate) const SECOND_LAYER_SEED: u32 = 0x1B0D_7C25;

/// Pedal noise generator of one piano layer.
#[derive(Debug, Clone)]
pub(super) struct PedalNoise {
    sample_rate: f32,
    noise_scale: f32,
    seed: u32,
    voicing: Voicing,
    /// The program has no such piano layer playing: the video voicing stays quiet.
    out_of_scene: bool,
    rng: Rng,
    bank: Bank,
    /// The damper pedal of the video voicing, silent unless that voicing is on. Built with the
    /// layer, because switching the voicing runs on the audio thread and must not allocate or
    /// free.
    video: Video,
    events: [Event; 4],
    travel: Travel,
    now: u64,
    rustle_bands: [Band; 2],
    click_band: Band,
    click_pan: [f32; 2],
    rumble_band: [Band; 2],
    /// Second stage of the felt and rumble bands, only in a steep voicing.
    rustle_steep: [Band; 2],
    rumble_steep: [Band; 2],
    rumble: f32,
    rumble_decay: f32,
    string_band: Band,
    awake: bool,
}

impl PedalNoise {
    /// Allocates: construct off the audio thread.
    pub(super) fn new(sample_rate: f32, seed: u32) -> Self {
        Self::with_video(sample_rate, seed, Video::new(sample_rate, seed))
    }

    /// Becomes what [`PedalNoise::new`] with `seed` builds, in the voicing it has now, without
    /// touching the heap.
    pub(super) fn reseed(&mut self, seed: u32) {
        let voicing = self.voicing;
        // The empty stand-in holds no heap memory.
        let mut video = std::mem::take(&mut self.video);
        video.reset(seed);
        *self = Self::with_video(self.sample_rate, seed, video);
        self.set_voicing(voicing);
    }

    fn with_video(sample_rate: f32, seed: u32, video: Video) -> Self {
        let mut rng = Rng::new(seed);
        let bank = Bank::new(sample_rate, &mut rng);
        Self {
            sample_rate,
            noise_scale: (sample_rate / NOISE_REFERENCE_HZ).sqrt(),
            seed,
            voicing: Voicing::Video,
            out_of_scene: false,
            bank,
            video,
            rng,
            events: KINDS.map(Event::idle),
            travel: Travel::default(),
            now: 0,
            rustle_bands: [band(RUSTLE_BAND_HZ, sample_rate); 2],
            click_band: band(CLICK_BAND_HZ, sample_rate),
            click_pan: [1.0, 1.0],
            rumble_band: [band(RUMBLE_BAND_HZ, sample_rate); 2],
            rustle_steep: [band(RUSTLE_BAND_HZ, sample_rate); 2],
            rumble_steep: [band(RUMBLE_BAND_HZ, sample_rate); 2],
            rumble: 0.0,
            rumble_decay: 0.0,
            string_band: band(STRING_BAND_HZ, sample_rate),
            awake: false,
        }
    }

    #[cfg(test)]
    fn clone_video_for_test(&self) -> Video {
        self.video.clone()
    }

    /// `true` while any part of the noise is still sounding.
    #[cfg(test)]
    pub(super) fn sounding(&self) -> bool {
        self.awake || self.video.sounding()
    }

    pub(super) fn seed(&self) -> u32 {
        self.seed
    }

    pub(super) fn voicing(&self) -> Voicing {
        self.voicing
    }

    /// Changes the voicing. Stops what is sounding; the seed and the pedal travel stay.
    pub(super) fn set_voicing(&mut self, voicing: Voicing) {
        if voicing == self.voicing {
            return;
        }
        self.silence();
        self.voicing = voicing;
        if voicing == Voicing::Video {
            self.video.reset(self.seed);
        }
        let bands = voicing.bands();
        self.rustle_bands = [band(bands.rustle_hz, self.sample_rate); 2];
        self.rumble_band = [band(bands.rumble_hz, self.sample_rate); 2];
        self.rustle_steep = self.rustle_bands;
        self.rumble_steep = self.rumble_band;
    }

    /// Turns a voicing on, or off (back to the default) if it is the one playing.
    pub(super) fn switch_voicing(&mut self, voicing: Voicing, on: bool) {
        if on {
            self.set_voicing(voicing);
        } else if self.voicing == voicing {
            self.set_voicing(Voicing::default());
        }
    }

    /// Stops all sound at once (PANIC, Pedal Noise switched off).
    pub(super) fn silence(&mut self) {
        self.video.silence();
        if !self.awake {
            return;
        }
        self.events = KINDS.map(Event::idle);
        self.bank.clear();
        self.rumble = 0.0;
        for band in self
            .rustle_bands
            .iter_mut()
            .chain(&mut self.rumble_band)
            .chain(&mut self.rustle_steep)
            .chain(&mut self.rumble_steep)
        {
            band.clear();
        }
        self.click_band.clear();
        self.string_band.clear();
        self.awake = false;
    }

    /// Every sustain controller value, moving or not: the pedal speed comes from these.
    pub(super) fn observe_damper(&mut self, value: u8) {
        self.travel.observe(value, self.now, self.sample_rate);
    }

    /// Whether the layer is in the playing scene, for the next pedal movements.
    pub(super) fn set_in_scene(&mut self, in_scene: bool) {
        self.out_of_scene = !in_scene;
    }

    pub(super) fn in_scene(&self) -> bool {
        !self.out_of_scene
    }

    /// The dampers left (`down`) or returned to the strings.
    pub(super) fn damper(&mut self, down: bool) {
        if self.voicing == Voicing::Video {
            let travel = self.travel.seconds(self.sample_rate);
            if self.out_of_scene {
                // What rings from before is still damped by a release.
                if !down {
                    self.video.damp();
                }
            } else if down {
                self.video.press(travel);
            } else {
                self.video.release(travel);
            }
            return;
        }
        let speed = self.travel.speed(self.sample_rate);
        let t60 = if down {
            let rumble = self.voicing.rumble();
            self.rumble = rumble.level * (0.3 + 0.7 * speed) * self.rng.gain_jitter(2.0);
            rumble.t60_s
        } else {
            RUMBLE_DAMPED_T60_S
        };
        self.rumble_decay = (-6.907_755 / (t60 * self.sample_rate)).exp();
        let kind = if down {
            Kind::DamperDown
        } else {
            Kind::DamperUp
        };
        self.start(kind, speed);
    }

    /// Soft (una corda) pedal moved; `value` is the controller value of the movement.
    pub(super) fn soft(&mut self, value: u8) {
        self.start(Kind::SoftShift, switch_speed(value));
    }

    /// Sostenuto pedal moved.
    pub(super) fn sostenuto(&mut self, value: u8) {
        self.start(Kind::Sostenuto, switch_speed(value));
    }

    fn start(&mut self, kind: Kind, speed: f32) {
        let angle = std::f32::consts::FRAC_PI_4 * (1.0 + CLICK_PAN_SPREAD * self.rng.bipolar());
        self.click_pan = [angle.cos(), angle.sin()];
        self.events[kind as usize].start(speed, self.sample_rate, &mut self.rng, self.voicing);
        self.awake = true;
    }

    /// One frame: left, right and the send into the string resonators.
    #[inline]
    pub(super) fn next_frame(&mut self) -> [f32; 3] {
        self.now += 1;
        let [l, r, send] = self.model_frame();
        // Silent unless the video voicing is on: `set_voicing` silences it.
        if !self.video.sounding() {
            return [l, r, send];
        }
        let [video_l, video_r] = self.video.next_frame();
        [l + video_l, r + video_r, send]
    }

    /// The knock, felt, click and rumble model that all voicings share.
    #[inline]
    fn model_frame(&mut self) -> [f32; 3] {
        if !self.awake {
            return [0.0; 3];
        }
        let mut force = [0.0f32; MODES];
        let (mut rustle, mut click, mut strings) = (0.0f32, 0.0f32, 0.0f32);
        let mut moving = false;
        for e in &mut self.events {
            moving |= e.active();
            let feed = e.step(&mut force);
            rustle += feed.rustle;
            click += feed.click;
            strings += feed.strings;
        }
        let [mut l, mut r] = self.bank.process(&force);

        // Felt: partly common, partly independent in each ear.
        let common = self.noise();
        let side_l = 0.7 * common + 0.7 * self.noise();
        let side_r = 0.7 * common + 0.7 * self.noise();
        let steep = self.voicing.steep();
        let mut felt_l = self.rustle_bands[0].process(side_l * rustle);
        let mut felt_r = self.rustle_bands[1].process(side_r * rustle);
        if steep {
            felt_l = self.rustle_steep[0].process(felt_l);
            felt_r = self.rustle_steep[1].process(felt_r);
        }
        l += RUSTLE_GAIN * felt_l;
        r += RUSTLE_GAIN * felt_r;

        let tick = self.noise() * click;
        let tick = self.click_band.process(tick);
        l += tick * self.click_pan[0];
        r += tick * self.click_pan[1];

        // The narrow low band passes little of the noise; the gain makes it up.
        let mut low_l = self.noise();
        let mut low_r = self.noise();
        if let Some(share) = self.voicing.rumble_common_share() {
            // Power of each ear unchanged, `share` of it the same in both.
            let common = self.noise() * share.sqrt();
            let own = (1.0 - share).sqrt();
            low_l = common + own * low_l;
            low_r = common + own * low_r;
        }
        let mut under_l = self.rumble_band[0].process(low_l * self.rumble);
        let mut under_r = self.rumble_band[1].process(low_r * self.rumble);
        if steep {
            under_l = self.rumble_steep[0].process(under_l);
            under_r = self.rumble_steep[1].process(under_r);
        }
        l += RUMBLE_MAKEUP * under_l;
        r += RUMBLE_MAKEUP * under_r;
        self.rumble *= self.rumble_decay;
        if self.rumble < 1e-4 {
            self.rumble = 0.0;
        }

        let send = self.string_band.process(common * strings) * STRING_SEND;
        self.awake = moving || self.rumble > 0.0 || self.bank.ringing();
        [l * LEVEL, r * LEVEL, send]
    }

    #[inline]
    fn noise(&mut self) -> f32 {
        self.rng.bipolar() * self.noise_scale
    }
}

fn band((lo, hi): (f32, f32), sample_rate: f32) -> Band {
    Band::new(lo, hi, sample_rate)
}

/// Speed of a switch-like pedal that only reports its value (release values are small).
/// ASSUMED: the soft and sostenuto pedals move at a middling speed.
fn switch_speed(value: u8) -> f32 {
    0.4 + 0.4 * f32::from(value.min(127)) / 127.0
}

#[cfg(test)]
mod speed_tests {
    use super::*;

    #[test]
    fn switch_pedals_move_at_a_middling_speed() {
        assert_eq!(switch_speed(0), 0.4);
        assert!((switch_speed(255) - 0.8).abs() < 1e-6);
    }
}

#[cfg(test)]
mod tests;
