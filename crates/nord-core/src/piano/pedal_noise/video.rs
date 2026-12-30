//! The damper pedal of the video voicing: six sounds of [`table`] (a hard, a firm, a medium and
//! a soft press, a quiet and a loud release), chosen by how fast the pedal moved.
//!
//! EMPIRICAL: derived with `tools/pedal_noise_fit.py` from the audio of two Stage 4 Triple Pedal 2
//! videos that play the same samples. The one with the pedal meter on screen tells the sounds
//! apart and holds the long tail and the soft press; the other, a cleaner line recording, gives
//! the tone and level of the hard press, the medium press and the release. The level against a
//! note comes from a phone video of a third Stage 4. Sources, method, fit error and limits:
//! `docs/research/piano-pedal-noise-compare.md` s5.
//!
//! Each sound has a mid and a side part, so left and right differ as recorded. The pedal's own
//! mechanics are not modelled. A sound is decaying partials with their phases plus noise bands
//! with a level over time (`voice`), about 1200 numbers a sound, not audio. Fixed size: no allocation, lock or I/O.

#[path = "video_table.rs"]
mod table;
#[path = "video_voice.rs"]
mod voice;

use crate::per_rate::PerRate;
use voice::{decay, Energies, Sound, Voice};
/// Output scale from the recording's units. EMPIRICAL: between the two readings of the phone
/// video's thud against its chord on the factory White Grand (a velocity-80 D3 F3 A3, the chord's
/// velocity and notes unknown): the hard press peaks about 1 dB under it (video 2 dB) and its
/// 300 ms RMS is about 1.5 dB under the video's.
const VIDEO_LEVEL: f32 = 0.18;

/// Press travel up to which the hard sound plays alone, at which the firm and the medium one do,
/// and from which the soft one does, with a crossfade between neighbours. EMPIRICAL ends: the meter video's
/// loud presses take under one video frame (33 ms) and a foot press of the phone video, about
/// 0.15 s, gives the soft sound's lines (130, 261, 276 Hz). ASSUMED: the travels of the firm and
/// medium sounds, heard in a video that does not show the pedal.
const HARD_PRESS_S: f32 = 0.033;
const FIRM_PRESS_S: f32 = 0.055;
const MEDIUM_PRESS_S: f32 = 0.09;
const SOFT_PRESS_S: f32 = 0.15;

/// `(travel s, dB)` of a release. EMPIRICAL from the demo's side channel: full for releases of
/// about 80 ms or less, about 15 dB under at 0.14 s, silent from 0.25 s.
const RELEASE_LAW: [(f32, f32); 2] = [(0.08, 0.0), (0.14, -15.0)];
const RELEASE_SILENT_S: f32 = 0.25;

/// Release travel up to which the loud release plays, and from which only the quiet one does.
/// EMPIRICAL sound: the line recording's releases after a slammed pedal are about 16 dB over its
/// quiet ones. ASSUMED travels: that video does not show the pedal. Only what reads as a jump is
/// loud, because a moving pedal is timed to the half position, where it releases.
const SLAM_RELEASE_S: f32 = 0.005;
const QUIET_RELEASE_S: f32 = 0.02;

/// Time to -60 dB of a press once the dampers are back. EMPIRICAL: the line recording falls
/// quiet above 300 Hz soon after a release. Over its four releases the render's band levels are
/// 1.4 dB off on average with this, 1.6 dB with 1 s and 2.2 dB with 2.5 s.
const DAMPED_T60_S: f32 = 0.4;

/// Gains of the hard, firm, medium and soft sound for a press that travelled `travel_s` seconds.
fn press_gains(travel_s: f32) -> [f32; 4] {
    let share = |from: f32, to: f32| ((travel_s - from) / (to - from)).clamp(0.0, 1.0);
    let past_hard = share(HARD_PRESS_S, FIRM_PRESS_S);
    let past_firm = share(FIRM_PRESS_S, MEDIUM_PRESS_S);
    let past_medium = share(MEDIUM_PRESS_S, SOFT_PRESS_S);
    [
        1.0 - past_hard,
        past_hard - past_firm,
        past_firm - past_medium,
        past_medium,
    ]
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

/// Order of the sounds in [`Video::voices`].
const HARD: usize = 0;
const MEDIUM: usize = 1;
const SOFT: usize = 2;
const RELEASE: usize = 3;
/// The loud release of a slammed pedal.
const SLAM: usize = 4;
/// A lighter fast press than [`HARD`].
const FIRM: usize = 5;
/// The sounds a press plays.
const PRESSES: [usize; 4] = [HARD, FIRM, MEDIUM, SOFT];

/// State of the video voicing's damper pedal.
#[derive(Debug, Clone, Default)]
pub(super) struct Video {
    sample_rate: f32,
    /// Mid and side voice of each sound. On the heap: together they are too big to copy over a
    /// small stack.
    voices: Vec<[Voice; 2]>,
}

impl Video {
    /// The voices of one rate are built once and copied, so only the first one pays for the noise
    /// band energies. Constructor only: it allocates.
    pub(super) fn new(sample_rate: f32, seed: u32) -> Self {
        static BUILT: PerRate<Video> = PerRate::new();
        let built = BUILT.get(u64::from(sample_rate.to_bits()), || {
            Self::build(sample_rate)
        });
        let mut video = Self::clone(&built);
        video.reset(seed);
        video
    }

    /// The voices of `sample_rate`, without their seeds.
    fn build(sample_rate: f32) -> Self {
        let sounds = [
            [&table::HARD_MID, &table::HARD_SIDE],
            [&table::MEDIUM_MID, &table::MEDIUM_SIDE],
            [&table::SOFT_MID, &table::SOFT_SIDE],
            [&table::RELEASE_MID, &table::RELEASE_SIDE],
            [&table::SLAM_MID, &table::SLAM_SIDE],
            [&table::FIRM_MID, &table::FIRM_SIDE],
        ];
        let mut energies = Energies::default();
        let voices = sounds
            .into_iter()
            .map(|sides| {
                sides.map(|sound| Voice::new(sound, table::BREAKPOINTS, sample_rate, &mut energies))
            })
            .collect();
        Self {
            sample_rate,
            voices,
        }
    }

    /// Back to the state of [`Video::new`] with `seed`. No allocation: safe on the audio thread.
    pub(super) fn reset(&mut self, seed: u32) {
        for (word, voice) in (1u32..).zip(self.voices.iter_mut().flatten()) {
            voice.reset(seed.wrapping_add(word.wrapping_mul(0x6C07_8965)));
        }
    }

    pub(super) fn sounding(&self) -> bool {
        self.voices.iter().flatten().any(Voice::awake)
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

    /// The dampers come back over the ringing presses.
    pub(super) fn damp(&mut self) {
        let damping = decay(DAMPED_T60_S, self.sample_rate);
        for event in PRESSES {
            self.voices[event].iter_mut().for_each(|v| v.damp(damping));
        }
    }

    /// Pedal up after `travel_s` seconds: the presses are damped and a quick pedal is heard.
    pub(super) fn release(&mut self, travel_s: f32) {
        self.damp();
        let quiet =
            ((travel_s - SLAM_RELEASE_S) / (QUIET_RELEASE_S - SLAM_RELEASE_S)).clamp(0.0, 1.0);
        for (event, gain) in [
            (SLAM, 1.0 - quiet),
            (RELEASE, quiet * release_gain(travel_s)),
        ] {
            self.voices[event].iter_mut().for_each(|v| v.strike(gain));
        }
    }

    /// One stereo frame.
    #[inline]
    pub(super) fn next_frame(&mut self) -> [f32; 2] {
        let (mut mid, mut side) = (0.0f32, 0.0f32);
        for [m, s] in &mut self.voices {
            mid += m.next();
            side += s.next();
        }
        [(mid + side) * VIDEO_LEVEL, (mid - side) * VIDEO_LEVEL]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn render(v: &mut Video, frames: usize) -> Vec<[f32; 2]> {
        (0..frames).map(|_| v.next_frame()).collect()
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
        assert_eq!(press_gains(0.0), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(press_gains(FIRM_PRESS_S), [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(press_gains(MEDIUM_PRESS_S), [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(press_gains(0.2), [0.0, 0.0, 0.0, 1.0]);
        let [hard, firm, medium, soft] = press_gains(0.06);
        assert!(hard == 0.0 && firm > 0.0 && medium > 0.0 && soft == 0.0);
    }

    #[test]
    fn a_medium_press_sits_between_the_hard_and_the_soft_one() {
        let level = |travel| peak(&pressed(travel));
        assert!(level(0.0) > level(FIRM_PRESS_S));
        assert!(level(FIRM_PRESS_S) > level(MEDIUM_PRESS_S));
        assert!(level(MEDIUM_PRESS_S) > level(1.0));
    }

    #[test]
    fn only_a_quick_release_is_heard() {
        assert_eq!(release_gain(0.0), 1.0);
        assert!((20.0 * release_gain(0.14).log10() + 15.0).abs() < 0.01);
        assert!(release_gain(0.1) > release_gain(0.14));
        assert_eq!(release_gain(0.3), 0.0);
        let under = 20.0 * (peak(&released(0.06)) / peak(&pressed(0.0))).log10();
        assert!((-18.0..-4.0).contains(&under), "{under}");
        // A slammed release is far louder than a quick one.
        assert!(peak(&released(0.0)) > 3.0 * peak(&released(0.06)));
        assert_eq!(peak(&released(0.5)), 0.0);
    }

    #[test]
    fn the_sounds_are_stereo_and_start_small() {
        for out in [pressed(0.0), pressed(1.0), released(0.0), released(0.06)] {
            let differ = out.iter().filter(|[l, r]| l != r).count();
            assert!(differ > out.len() / 4);
            assert!(peak(&out[..24]) < 0.3 * peak(&out), "no click");
        }
    }

    /// The recorded hard press holds for about a second, then falls.
    #[test]
    fn the_hard_press_rings() {
        let out = pressed(0.0);
        let fall = db_rms(&out[67_200..72_000]) - db_rms(&out[..4800]);
        assert!((-20.0..-6.0).contains(&fall), "{fall}");
    }

    #[test]
    fn a_release_damps_the_ring_of_a_press() {
        let level = |release: bool| {
            let mut v = Video::new(FS, 7);
            v.press(0.0);
            render(&mut v, 4800);
            if release {
                v.release(1.0);
            }
            db_rms(&render(&mut v, 96_000)[72_000..])
        };
        assert!(level(true) < level(false) - 10.0);
    }

    /// No sound comes back up after the stretch it was fitted on.
    #[test]
    fn every_sound_dies_away() {
        for travel in [0.0, MEDIUM_PRESS_S, 1.0] {
            let out = {
                let mut v = Video::new(FS, 7);
                v.press(travel);
                render(&mut v, 6 * 48_000)
            };
            let early = db_rms(&out[..24_000]);
            for second in out[48_000..].chunks(48_000) {
                assert!(db_rms(second) < early - 3.0, "travel {travel}");
            }
        }
        let out = released(0.0);
        assert!(db_rms(&out[19_200..]) < db_rms(&out[..19_200]) - 10.0);
    }

    #[test]
    fn it_is_deterministic_bounded_and_falls_silent() {
        let run = || {
            let mut v = Video::new(FS, 3);
            v.press(0.0);
            let out = render(&mut v, 45 * 48_000);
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
            &table::SLAM_MID,
            &table::SLAM_SIDE,
            &table::FIRM_MID,
            &table::FIRM_SIDE,
        ] {
            assert!(sound.partials.len() <= voice::MAX_PARTIALS);
            assert!(sound.bands.len() <= voice::MAX_BANDS);
        }
    }

    /// Switching the voicing back on reuses the voices; they must play as new ones do.
    #[test]
    fn a_reset_video_is_a_fresh_one() {
        let mut used = Video::new(FS, 7);
        used.press(0.0);
        render(&mut used, 4800);
        used.release(0.0);
        render(&mut used, 100);
        used.reset(9);
        let fresh = Video::new(FS, 9);
        assert_eq!(format!("{used:?}"), format!("{fresh:?}"));
    }
}
