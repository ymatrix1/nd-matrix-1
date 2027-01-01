//! What the key-up sample's level takes from the note it ends (issue #1721).
//!
//! The SMP keeps a level meter of every voice in dB, and at note-off the ARM reads the note's
//! and turns the key-up record down by it (`npno_level/key_up.rs`). Here every note voice keeps
//! its own meter: the peak of its output before the zone gain. EMPIRICAL: that peak follows the
//! SMP meter of the LLE within 3 dB, with no fitted offset, for one note (Velvet Grand, note 60,
//! velocity 90) at 0.1, 0.5, 1, 2 and 4 s: the LLE bytes are printed by
//! `tools/lle_piano_meter.py` and the engine side is the factory test below
//! (`docs/research/piano-keyup-release-swell.md`).
//!
//! Sounds without a key-up record, and `--legacy-piano-keyup`, play the engine key-up, whose
//! loudest window is held to [`KEY_UP_RATIO`] of the note's RMS (D1847, ASSUMED).

use super::{LoadedPianoStroke, PianoLayer};

/// Loudest key-up window against the note's level at key-up (-9 dB). ASSUMED: chosen so that the
/// note's own release plus the key-up stays at or under the level held just before, which is what
/// recordings show (about 0 to -4 dB). -6 dB left more programs above it, mostly through effects.
pub(super) const KEY_UP_RATIO: f32 = 0.35;
/// Time constant of the note meter. ASSUMED: longer than a period of the lowest keys' second
/// partial, short against a piano decay.
const METER_TAU_S: f32 = 0.030;
/// Window of the key-up sample's level. ASSUMED: as the release measure of the research note.
const WINDOW_S: f32 = 0.020;
/// Part of the key-up sample searched for its loudest window. ASSUMED, same source.
const SEARCH_S: f32 = 0.140;

/// Release time of the meter's peak. ASSUMED: the SMP's meter ballistics are not read; longer
/// than a period of the lowest keys, short against a piano decay.
const PEAK_TAU_S: f32 = 0.030;

/// The per-sample-rate coefficients of [`Meter::push`].
#[derive(Debug, Clone, Copy)]
pub(super) struct MeterStep {
    mean: f32,
    peak: f32,
}

impl MeterStep {
    pub(super) fn new(sample_rate: f32) -> Self {
        let mean = 1.0 / (METER_TAU_S * sample_rate);
        Self {
            mean,
            peak: (-1.0 / (PEAK_TAU_S * sample_rate)).exp(),
        }
    }
}

/// Running level of one voice's output, before the zone gain.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Meter {
    mean_square: f32,
    peak: f32,
    frames: u32,
}

impl Meter {
    /// Takes one output frame. The first frames are a plain average, so a key let go at once is
    /// not read low.
    #[inline]
    pub(super) fn push(&mut self, left: f32, right: f32, step: MeterStep) {
        self.frames = self.frames.saturating_add(1);
        let weight = (1.0 / self.frames as f32).max(step.mean);
        let power = 0.5 * (left * left + right * right);
        self.mean_square += weight * (power - self.mean_square);
        self.peak = left.abs().max(right.abs()).max(self.peak * step.peak);
    }
}

/// The meter byte the ARM would read for an output peak: whole dB below full scale, 1..=96.
/// VERIFIED: the clamp `-96..=-1` (when `[core + 0x44] == 0`) and scale `X = -5 * byte` in
/// OS v1.66 `bank0_CODE.bin` (`0xC003A91C`, `0xC003A9C0..0xC003A9E4`), checked by
/// `tools/verify_keyup_level_arm.py` and `the_meter_byte_is_whole_db_clamped_as_the_arm_does`.
/// ASSUMED: rounding to the nearest dB.
fn attenuation_db(peak: f32) -> u8 {
    if peak <= 0.0 {
        return 96;
    }
    (-20.0 * peak.log10()).round().clamp(1.0, 96.0) as u8
}

/// Mean square of the loudest window near the start of a key-up stroke, at unit voice gain. Reads
/// at most `SEARCH_S` of the sample and allocates nothing.
fn onset_mean_square(stroke: &LoadedPianoStroke, start_frame: f64) -> f32 {
    let start = (start_frame.max(0.0) as usize).min(stroke.pcm.len());
    let end = (start + (SEARCH_S * stroke.sample_rate) as usize).min(stroke.pcm.len());
    let window = ((WINDOW_S * stroke.sample_rate) as usize).max(1);
    let right = stroke.pcm_right.as_deref().unwrap_or(&stroke.pcm);
    let mut loudest = 0.0f32;
    let mut from = start;
    while from < end {
        let to = (from + window).min(end);
        let sum: f32 = (from..to)
            .map(|i| {
                let l = stroke.pcm[i];
                let r = right.get(i).copied().unwrap_or(l);
                0.5 * (l * l + r * r)
            })
            .sum();
        loudest = loudest.max(sum / window as f32);
        from += window / 2 + 1;
    }
    loudest * stroke.gain * stroke.gain
}

impl PianoLayer {
    /// The attenuation of the loudest released voice of `note`, as the firmware takes it (the
    /// smallest `X = -5 * byte` over the note's voices, initialized to `1000`, VERIFIED against
    /// OS v1.66 `bank0_CODE.bin` `0xC003A918`, `0xC003A95C..0xC003A968` by
    /// `tools/verify_keyup_level_arm.py`). 1 dB while nothing has been rendered for them (ASSUMED:
    /// diverges from the ARM at `0xC003A9EC..0xC003A9F4`, which returns without starting a key-up
    /// voice when no voice matched). The dB it gives is checked against the SMP by
    /// `the_engine_meter_follows_the_smp_meter_on_velvet_grand`.
    pub(super) fn key_up_attenuation_db(&self, note: u8) -> u8 {
        let (mut peak, mut heard) = (0.0f32, false);
        for v in &self.voices {
            if v.active && !v.is_release_sample && v.note == note && (v.releasing || v.sustained) {
                peak = peak.max(v.meter.peak);
                heard |= v.meter.frames > 0;
            }
        }
        if heard {
            attenuation_db(peak)
        } else {
            1
        }
    }

    /// `amp` of the key-up voice of `note`, no louder than [`KEY_UP_RATIO`] of what its released
    /// voices put out. Unchanged while nothing has been rendered for them.
    pub(super) fn capped_key_up_amp(
        &self,
        amp: f32,
        note: u8,
        stroke_idx: usize,
        start_frame: f64,
    ) -> f32 {
        let (mut note_power, mut heard) = (0.0f32, false);
        for v in &self.voices {
            if v.active && v.releasing && !v.is_release_sample && v.note == note {
                note_power += v.meter.mean_square;
                heard |= v.meter.frames > 0;
            }
        }
        let key_power = self
            .sound
            .as_ref()
            .and_then(|s| s.strokes.get(stroke_idx))
            .map_or(0.0, |st| onset_mean_square(st, start_frame));
        if !heard || key_power <= 0.0 {
            return amp;
        }
        amp.min(KEY_UP_RATIO * (note_power / key_power).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piano::NpnoSound;

    #[test]
    fn the_meter_reads_a_steady_tone_from_its_first_frame() {
        let step = MeterStep::new(48_000.0);
        let mut m = Meter::default();
        m.push(0.5, 0.5, step);
        assert!((m.mean_square - 0.25).abs() < 1e-6);
        assert!((m.peak - 0.5).abs() < 1e-6);
        for _ in 0..48_000 {
            m.push(0.1, -0.1, step);
        }
        assert!((m.mean_square - 0.01).abs() < 1e-4, "{}", m.mean_square);
        assert!((m.peak - 0.1).abs() < 1e-6, "{}", m.peak);
    }

    #[test]
    fn the_meter_byte_is_whole_db_clamped_as_the_arm_does() {
        assert_eq!(attenuation_db(1.5), 1);
        assert_eq!(attenuation_db(0.1), 20);
        assert_eq!(attenuation_db(1e-9), 96);
        assert_eq!(attenuation_db(0.0), 96);
    }

    #[test]
    fn the_onset_level_is_the_loudest_window_with_the_stroke_gain() {
        let mut pcm = vec![0.0f32; 48_000];
        pcm[2_000..4_000].fill(0.5);
        pcm[20_000..30_000].fill(1.0); // after the searched part
        let mut sound = NpnoSound::new_synthetic("s", 60, &pcm, 48_000.0);
        sound.strokes[0].gain = 2.0;
        let got = onset_mean_square(&sound.strokes[0], 0.0);
        assert!((got - 1.0).abs() < 0.01, "{got}");
        assert_eq!(onset_mean_square(&sound.strokes[0], 1e9), 0.0);
    }

    /// EMPIRICAL: the SMP meter bytes of the LLE for Velvet Grand, note 60, velocity 90, held
    /// (`tools/lle_piano_meter.py`), against the engine's meter of the same note. Returns early
    /// without the factory backup (D20).
    #[test]
    fn the_engine_meter_follows_the_smp_meter_on_velvet_grand() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        let bytes = archive
            .read_entry(&mut file, "Piano/Grand/Velvet Grand Med 6.1.npno")
            .unwrap();
        let sound = std::sync::Arc::new(NpnoSound::from_npno_bytes(&bytes).unwrap());
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(sound));
        piano.note_on(60, 90);
        let mut frame = 0usize;
        for (seconds, smp_db) in [(0.1, 14), (0.5, 22), (1.0, 27), (2.0, 35), (4.0, 44)] {
            while frame < (seconds * 48_000.0) as usize {
                piano.render_frame();
                frame += 1;
            }
            let got = i32::from(piano.key_up_attenuation_db(60));
            // Held, not released: read the voice itself.
            let peak = piano
                .voices
                .iter()
                .filter(|v| v.active && !v.is_release_sample && v.note == 60)
                .fold(0.0f32, |m, v| m.max(v.meter.peak));
            let engine_db = i32::from(attenuation_db(peak));
            assert!(
                (engine_db - smp_db).abs() <= 3,
                "{seconds} s: engine {engine_db} dB, SMP {smp_db} dB ({got})"
            );
        }
    }

    #[test]
    fn the_key_up_takes_the_loudest_released_voice_of_the_note() {
        let mut piano = PianoLayer::new(48_000.0);
        for (i, peak) in [0.5, 0.01].into_iter().enumerate() {
            let v = &mut piano.voices[i];
            v.active = true;
            v.releasing = true;
            v.note = 60;
            v.meter = Meter {
                mean_square: 0.0,
                peak,
                frames: 1,
            };
        }
        assert_eq!(piano.key_up_attenuation_db(60), attenuation_db(0.5));
    }

    /// With the slew on, the voice's `amp` is not its level: the meter must read the slew gain,
    /// so a soft strike gets about the same attenuation either way.
    #[test]
    fn a_slewed_voice_is_metered_by_its_slew_gain() {
        let image = crate::piano::npno_level::test_image(60, &[(0, 0, 0), (2, -5, 0)], 0);
        let mut sound = NpnoSound::new_synthetic("s", 60, &[0.5; 48_000], 48_000.0);
        sound.firmware_level =
            crate::piano::npno_level::NpnoLevel::parse(&image).map(std::sync::Arc::new);
        let sound = std::sync::Arc::new(sound);
        let attenuation = |slew: bool| {
            let mut piano = PianoLayer::new(48_000.0);
            piano.set_sound(Some(sound.clone()));
            piano.firmware_slew = slew;
            piano.note_on(60, 20);
            for _ in 0..4_800 {
                piano.render_frame();
            }
            piano.note_off(60);
            i32::from(piano.key_up_attenuation_db(60))
        };
        let (plain, slewed) = (attenuation(false), attenuation(true));
        assert!(plain > 9, "a soft strike reads well down: {plain} dB");
        assert!((slewed - plain).abs() <= 2, "{slewed} against {plain} dB");
    }
}
