//! `PianoLayer` side of the opt-ins `firmware_dyn_comp_law` and `firmware_soft_release` (D1293).
//! Both act only on sounds with a `.npno` level model; SFZ and synthetic sounds are unchanged.

use super::npno_level::NpnoLevel;
use super::{PianoCategory, PianoLayer};

/// Engine time constant of a released note (ASSUMED engine constant).
pub(super) const RELEASE_TAU_S: f32 = 0.080;
/// Key-up sample scale of the engine path without Soft Release (ASSUMED engine constant).
pub(super) const KEY_UP_SCALE: f32 = 0.30;

impl PianoLayer {
    fn level_model(&self) -> Option<&NpnoLevel> {
        self.sound.as_ref()?.firmware_level.as_deref()
    }

    /// `true` when the firmware Dyn Comp law replaces the engine's compressor.
    pub(super) fn dyn_comp_law_active(&self) -> bool {
        self.firmware_dyn_comp_law && self.firmware_velocity_level && self.level_model().is_some()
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
        string_res: bool,
    ) -> Option<f32> {
        let model = self.level_model().filter(|_| self.firmware_soft_release)?;
        if !self.soft_key_up() {
            return Some(KEY_UP_SCALE);
        }
        let touch = self.touch_curve();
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
            .and_then(|v| v.own_release_dec.flatten())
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
    fn soft_release_lowers_the_key_up_sample() {
        let mut piano = layer(1, 2);
        assert_eq!(
            piano.soft_release_key_up_scale(60, 90, true),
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
        let scale = piano.soft_release_key_up_scale(60, 90, true).unwrap();
        assert_eq!(scale, KEY_UP_SCALE * (word(true) / word(false)));
        assert!(scale > 0.0 && scale < KEY_UP_SCALE, "{scale}");
        piano.soft_release = false;
        assert_eq!(
            piano.soft_release_key_up_scale(60, 90, true),
            Some(KEY_UP_SCALE)
        );
    }

    #[test]
    fn the_law_replaces_the_compressor_only_when_a_level_model_exists() {
        let mut piano = layer(0, 0);
        piano.dyn_comp = 3;
        assert_eq!(piano.level_dyn_comp(), 0);
        assert_eq!(piano.effective_dyn_comp(), 3);
        piano.firmware_dyn_comp_law = true;
        assert_eq!(piano.level_dyn_comp(), 3);
        assert_eq!(piano.effective_dyn_comp(), 0);
        piano.firmware_velocity_level = false;
        assert_eq!(piano.effective_dyn_comp(), 3);
    }
}
