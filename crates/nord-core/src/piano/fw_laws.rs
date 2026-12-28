//! `PianoLayer` side of the opt-ins `firmware_dyn_comp_law` and `firmware_soft_release` (D1293).
//! Both act only on sounds with a `.npno` level model; SFZ and synthetic sounds are unchanged.

use super::npno_level::{NpnoLevel, XLaw};
use super::touch_curve::TouchCurve;
use super::{PianoCategory, PianoLayer};

/// Engine time constant of a released note (ASSUMED engine constant).
pub(super) const RELEASE_TAU_S: f32 = 0.080;

/// The time constant a releasing voice takes from its sound, or `None` for the engine's own.
/// `time_law` is `firmware_release_time` (the code's own time); otherwise the voice has Soft
/// Release under `firmware_soft_release`, which scales the engine's time.
pub(super) fn release_tau(
    model: &NpnoLevel,
    record: usize,
    key: u8,
    soft: bool,
    time_law: bool,
) -> Option<f32> {
    if time_law {
        model.release_tau_s(record, key, soft)
    } else {
        model.soft_release_tau_s(record, key, RELEASE_TAU_S)
    }
}
/// Key-up sample scale of the engine path without Soft Release (ASSUMED engine constant).
pub(super) const KEY_UP_SCALE: f32 = 0.30;

impl PianoLayer {
    fn level_model(&self) -> Option<&NpnoLevel> {
        self.sound.as_ref()?.firmware_level.as_deref()
    }

    /// `true` when the firmware Dyn Comp law replaces the engine's compressor.
    pub(super) fn dyn_comp_law_active(&self) -> bool {
        self.firmware_dyn_comp_law
            && self.firmware_velocity_level
            // Only where the law is checked: a version 6 library (the gate of older ones is
            // EMPIRICAL), and a harpsichord only with its `X >> 2` shift. Elsewhere the engine
            // Dyn Comp stays.
            && self.level_model().is_some_and(|m| {
                m.dyn_comp_eligible() && (!m.is_harpsichord() || self.firmware_harpsichord_touch)
            })
    }

    /// The Dyn Comp setting of the level model (0 unless the law is active and the sound takes it).
    pub(super) fn level_dyn_comp(&self) -> u8 {
        let eligible = self.level_model().is_some_and(NpnoLevel::dyn_comp_eligible);
        if self.dyn_comp_law_active() && eligible {
            self.dyn_comp.min(3)
        } else {
            0
        }
    }

    /// What changes the velocity word `X` of this layer's voices.
    pub(super) fn level_x_law(&self) -> XLaw {
        XLaw {
            dyn_comp: self.level_dyn_comp(),
            harpsichord_shift: self.firmware_harpsichord_touch,
            position_word: self.timbre_position_word(),
            meter_db: 0,
        }
    }

    /// Soft Release is on, under the firmware data, for a sound that has some.
    pub(super) fn soft_key_up(&self) -> bool {
        self.firmware_soft_release
            && self.soft_release
            && !(self.type_gating
                && self.sound.as_ref().and_then(|s| s.category) == Some(PianoCategory::Clav))
            && self.level_model().is_some_and(NpnoLevel::has_soft_release)
    }

    /// Engine-path key-up scale under `firmware_soft_release`: the engine constant times the
    /// ratio of the soft to the normal firmware key-up level. `None` when the switch or the model
    /// is absent.
    pub(super) fn soft_release_key_up_scale(
        &self,
        note: u8,
        velocity: u8,
        touch: TouchCurve,
        string_res: bool,
    ) -> Option<f32> {
        let model = self.level_model().filter(|_| self.firmware_soft_release)?;
        if !self.soft_key_up() {
            return Some(KEY_UP_SCALE);
        }
        let (_, normal) = model.key_up(note, velocity, touch, false, string_res)?;
        let (_, soft) = model.key_up(note, velocity, touch, true, string_res)?;
        Some(KEY_UP_SCALE * (soft as f32 / normal.max(1) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::super::npno_level::{set_facts, test_image};
    use super::super::NpnoSound;
    use super::*;
    use std::sync::Arc;

    /// One-stroke sound of class 5 with release codes 46 / 52 and a soft key-up byte.
    fn layer(flag: u8, kind: u8) -> PianoLayer {
        layer_of(flag, kind, |_| ())
    }

    fn layer_of(flag: u8, kind: u8, edit: impl Fn(&mut [u8])) -> PianoLayer {
        let mut image = test_image(60, &[(0, 0, 0), (2, -5, 0)], 0);
        set_facts(&mut image, 0x0464, flag, kind);
        image[0x44] = 5;
        image[0x5CE + 60] = -10i8 as u8;
        for record in 0..2 {
            let at = 0x75E + 0x76 * record;
            image[at + 0x72..at + 0x74].copy_from_slice(&[46, 52]);
            image[at + 0x05] = 255;
        }
        edit(&mut image);
        let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 96_000], 48_000.0);
        let stroke = sound.strokes[0].clone();
        sound.strokes = vec![stroke; 2];
        sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(Arc::new(sound)));
        piano.soft_release = true;
        piano
    }

    /// Note envelope `ms` after the key release.
    fn env_after(piano: &mut PianoLayer, ms: usize) -> f32 {
        piano.note_on(60, 100);
        piano.note_off(60);
        for _ in 0..48 * ms {
            piano.render_frame();
        }
        piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample)
            .map_or(0.0, |v| v.env)
    }

    #[test]
    fn soft_release_time_comes_from_the_stroke_codes() {
        let mut off = layer(1, 0);
        assert!((env_after(&mut off, 100) - (-0.1f32 / 0.180).exp()).abs() < 1e-3);
        let mut on = layer(1, 0);
        on.firmware_soft_release = true;
        assert!((env_after(&mut on, 100) - (-0.1f32 / 0.160).exp()).abs() < 1e-3);
        // Computed once per voice, not on every frame.
        let dec = on
            .voices
            .iter()
            .find(|v| v.active && v.releasing && !v.is_release_sample)
            .and_then(|v| v.own_release_dec.and_then(|(_, dec)| dec))
            .expect("cached");
        assert!((dec - (-1.0f32 / (48_000.0 * 0.160)).exp()).abs() < 1e-6);
    }

    /// A class without per-stroke codes reads the key code of the key that sounds: with the
    /// octave shift that is not the key played.
    #[test]
    fn soft_release_reads_the_code_of_the_shifted_key() {
        // Stroke codes 46 / 52; key code 46 at key 60 (time doubles) and 52 at key 72 (same).
        let by_key = |image: &mut [u8]| {
            image[0x44] = 14;
            image[0x238 + 60] = 46;
            image[0x238 + 72] = 52;
        };
        for (shift, tau) in [(0, 0.160f32), (1, 0.080)] {
            let mut piano = layer_of(1, 0, by_key);
            piano.firmware_soft_release = true;
            piano.octave_shift = shift;
            let env = env_after(&mut piano, 100);
            assert!((env - (-0.1 / tau).exp()).abs() < 1e-3, "{shift} {env}");
        }
    }

    #[test]
    fn a_shaped_or_bare_sound_keeps_the_normal_release_time() {
        for (flag, kind) in [(1, 2), (0, 0)] {
            let mut piano = layer(flag, kind);
            piano.firmware_soft_release = true;
            let env = env_after(&mut piano, 100);
            assert!(
                (env - (-0.1f32 / 0.080).exp()).abs() < 1e-3,
                "{flag} {kind} {env}"
            );
        }
    }

    #[test]
    fn the_release_time_switch_plays_the_sounds_own_time_with_or_without_soft_release() {
        for (soft, tau) in [(false, 0.044f32), (true, 0.088)] {
            let mut piano = layer(1, 0);
            piano.soft_release = soft;
            piano.firmware_release_time = true;
            let env = env_after(&mut piano, 100);
            assert!(
                (env - (-0.1f32 / tau).exp()).abs() < 1e-3,
                "soft {soft}: {env}"
            );
        }
        let mut off = layer(1, 0);
        off.soft_release = false;
        assert!((env_after(&mut off, 100) - (-0.1f32 / 0.080).exp()).abs() < 1e-3);
        // Under a half pedal the engine keeps its own time.
        let mut half = layer(1, 0);
        half.firmware_release_time = true;
        half.damper_half = true;
        assert!((env_after(&mut half, 100) - (-0.1f32 / 0.180).exp()).abs() < 1e-3);
    }

    /// Release type 1 without Soft Release falls linearly over the per-key code's time.
    #[test]
    fn a_timed_ramp_falls_linearly_without_soft_release() {
        let ramp = |flag: u8, soft: bool| {
            let mut piano = layer_of(flag, 1, |image| image[0x238 + 60] = 23);
            piano.soft_release = soft;
            piano.firmware_release_time = true;
            piano
        };
        let time = crate::piano::ramp_release::ramp_seconds(23);
        // Soft Release off, and on for a sound without the data.
        for (flag, soft) in [(1, false), (0, true)] {
            for ms in [2usize, 7, 12] {
                let env = env_after(&mut ramp(flag, soft), ms);
                let want = 1.0 - ms as f32 * 1e-3 / time;
                assert!(
                    (env - want).abs() < 2e-3,
                    "{flag} {soft} {ms}: {env} {want}"
                );
            }
            assert_eq!(env_after(&mut ramp(flag, soft), 20), 0.0);
        }
        // Soft Release with data: exponential, the record's soft code.
        let env = env_after(&mut ramp(1, true), 20);
        assert!((env - (-0.020f32 / 0.088).exp()).abs() < 1e-3, "{env}");
        // Off the switch the engine keeps its time.
        let mut off = ramp(1, false);
        off.firmware_release_time = false;
        assert!((env_after(&mut off, 20) - (-0.020f32 / 0.080).exp()).abs() < 1e-3);
    }

    /// The half pedal marks a released voice with `soft_release`; after the lift that mark must
    /// not select the sound's Soft Release code.
    #[test]
    fn a_half_pedal_mark_is_not_soft_release_after_the_lift() {
        let mut piano = layer(1, 0);
        piano.soft_release = false;
        piano.firmware_release_time = true;
        piano.damper_half = true;
        let held = env_after(&mut piano, 100);
        assert!((held - (-0.1f32 / 0.180).exp()).abs() < 1e-3, "{held}");
        piano.damper_half = false;
        for _ in 0..48 * 20 {
            piano.render_frame();
        }
        let v = piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample)
            .unwrap();
        assert!(
            (v.env - held * (-0.02f32 / 0.044).exp()).abs() < 1e-3,
            "{}",
            v.env
        );
    }

    /// A live change of the option reaches a voice that is already fading.
    #[test]
    fn switching_the_release_time_on_reaches_a_fading_voice() {
        let mut piano = layer(1, 0);
        piano.firmware_soft_release = true;
        let before = env_after(&mut piano, 50);
        piano.firmware_release_time = true;
        for _ in 0..48 * 50 {
            piano.render_frame();
        }
        let v = piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample)
            .unwrap();
        assert!(
            (v.env - before * (-0.05f32 / 0.088).exp()).abs() < 1e-3,
            "{}",
            v.env
        );
    }

    #[test]
    fn soft_release_lowers_the_key_up_sample() {
        let mut piano = layer(1, 2);
        assert_eq!(
            piano.soft_release_key_up_scale(60, 90, TouchCurve::Medium, true),
            None,
            "switch off"
        );
        piano.firmware_soft_release = true;
        // Soft byte -10 against normal byte 0: twenty level steps quieter.
        let model = piano.level_model().unwrap();
        let word = |soft| {
            let touch = piano.touch_curve();
            model.key_up(60, 90, touch, soft, true).unwrap().1 as f32
        };
        let scale = piano
            .soft_release_key_up_scale(60, 90, TouchCurve::Medium, true)
            .unwrap();
        assert_eq!(scale, KEY_UP_SCALE * (word(true) / word(false)));
        assert!(scale > 0.0 && scale < KEY_UP_SCALE, "{scale}");
        piano.soft_release = false;
        assert_eq!(
            piano.soft_release_key_up_scale(60, 90, TouchCurve::Medium, true),
            Some(KEY_UP_SCALE)
        );
    }

    #[test]
    fn a_library_older_than_version_6_keeps_the_engine_dyn_comp() {
        let mut piano = layer_of(0, 0, |image| set_facts(image, 0x0450, 0, 0));
        piano.dyn_comp = 3;
        assert!(piano.firmware_dyn_comp_law, "on by default");
        assert_eq!((piano.level_dyn_comp(), piano.effective_dyn_comp()), (0, 3));
    }

    #[test]
    fn the_law_replaces_the_compressor_only_when_a_level_model_exists() {
        let mut piano = layer(0, 0);
        piano.dyn_comp = 3;
        piano.firmware_dyn_comp_law = false;
        assert_eq!(piano.level_dyn_comp(), 0);
        assert_eq!(piano.effective_dyn_comp(), 3);
        piano.firmware_dyn_comp_law = true;
        assert_eq!(piano.level_dyn_comp(), 3);
        assert_eq!(piano.effective_dyn_comp(), 0);
        piano.firmware_velocity_level = false;
        assert_eq!(piano.effective_dyn_comp(), 3);
    }
}
