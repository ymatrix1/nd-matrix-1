//! Program Touch of a [`PianoLayer`]: which velocity curve a note-on plays.
//!
//! `PianoLayer::firmware_touch` (default `true` since D165) selects the firmware curves of
//! [`super::touch_curve`] for the layer's `touch` setting; off (`--legacy-piano-touch`), every
//! `.npno` note plays the Medium curve (the factory default, VERIFIED) and the other sounds the
//! ASSUMED power curves of `VelocityTouch::map_velocity`.
//! Checked by `tools/arm_touch_curves.py` (`arm-check`).

use super::touch_curve::TouchCurve;
use super::PianoLayer;

impl PianoLayer {
    /// The Touch curve the firmware level law plays: the layer's setting when
    /// `firmware_touch` is on, Medium otherwise.
    pub fn touch_curve(&self) -> TouchCurve {
        if self.firmware_touch {
            TouchCurve::from(self.touch)
        } else {
            TouchCurve::Medium
        }
    }

    /// Sets the firmware velocity positions (per Touch edit value) the next voices of `note`
    /// play, `None` for the positions of the velocity.
    pub(crate) fn set_note_positions(&mut self, note: u8, positions: Option<[u8; 3]>) {
        self.note_positions[usize::from(note.min(127))] = positions;
    }

    /// The positions set for the latest strike of `note`.
    pub(crate) fn note_positions(&self, note: u8) -> Option<[u8; 3]> {
        self.note_positions[usize::from(note.min(127))]
    }

    /// The Touch curve of the latest strike of `note`.
    pub(super) fn touch_curve_for(&self, note: u8) -> TouchCurve {
        self.curve_at(self.note_positions(note))
    }

    /// [`Self::touch_curve`], or the position of a strike that has its own.
    pub(super) fn curve_at(&self, positions: Option<[u8; 3]>) -> TouchCurve {
        let curve = self.touch_curve();
        match positions {
            Some(p) => TouchCurve::At(p[usize::from(curve.edit_value())]),
            None => curve,
        }
    }

    /// Voice amplitude of sounds without a firmware level model. Off: the ASSUMED power curve of
    /// the layer's Touch. On: the Medium response times the verified level ratio of the curve
    /// (`TouchCurve::gain_vs_medium`), so Medium keeps its response and only the Touch difference
    /// is firmware derived.
    pub(super) fn touch_fallback_amp(&self, velocity: u8) -> f32 {
        if self.firmware_touch {
            super::VelocityTouch::Medium.map_velocity(velocity)
                * self.touch_curve().gain_vs_medium(velocity)
        } else {
            self.touch.map_velocity(velocity)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::npno_level::{test_image, NpnoLevel};
    use super::super::{NpnoSound, VelocityTouch};
    use super::*;
    use std::sync::Arc;

    fn layer_with_model() -> PianoLayer {
        let image = test_image(60, &[(0, 66, 0), (0, 56, 16), (0, 36, 46)], 40);
        let model = Arc::new(NpnoLevel::parse(&image).unwrap());
        let mut sound = NpnoSound::new_synthetic("fw", 60, &[0.1; 64], 48_000.0);
        let stroke = sound.strokes[0].clone();
        sound.strokes = vec![stroke; 3];
        sound.firmware_level = Some(model);
        let mut layer = PianoLayer::new(48_000.0);
        layer.set_sound(Some(Arc::new(sound)));
        layer
    }

    #[test]
    fn default_follows_the_setting_and_legacy_is_medium() {
        let mut layer = PianoLayer::new(48_000.0);
        assert!(layer.firmware_touch, "on by default since D165");
        layer.touch = VelocityTouch::Light;
        assert_eq!(layer.touch_curve(), TouchCurve::Light);
        layer.touch = VelocityTouch::Heavy;
        assert_eq!(layer.touch_curve(), TouchCurve::Heavy);
        layer.firmware_touch = false;
        assert_eq!(layer.touch_curve(), TouchCurve::Medium);
    }

    #[test]
    fn fallback_is_the_assumed_power_curve_off_and_medium_scaled_on() {
        let mut layer = PianoLayer::new(48_000.0);
        layer.touch = VelocityTouch::Heavy;
        layer.firmware_touch = false;
        assert_eq!(
            layer.touch_fallback_amp(64),
            VelocityTouch::Heavy.map_velocity(64)
        );
        layer.firmware_touch = true;
        let medium = VelocityTouch::Medium.map_velocity(64);
        let heavy = layer.touch_fallback_amp(64);
        assert!((heavy - medium * TouchCurve::Heavy.gain_vs_medium(64)).abs() < 1e-7);
        layer.touch = VelocityTouch::Medium;
        assert_eq!(layer.touch_fallback_amp(64), medium, "Medium is unchanged");
    }

    #[test]
    fn npno_note_on_follows_the_touch_curve_only_when_enabled() {
        let level = |touch: VelocityTouch, on: bool| {
            let mut layer = layer_with_model();
            layer.touch = touch;
            layer.firmware_touch = on;
            layer.note_on(60, 40);
            layer.voices[0].amp
        };
        let medium = level(VelocityTouch::Medium, true);
        assert_eq!(
            level(VelocityTouch::Heavy, false),
            medium,
            "off ignores touch"
        );
        assert!(level(VelocityTouch::Heavy, true) < medium);
        assert!(level(VelocityTouch::Light, true) > medium);
    }

    #[test]
    fn a_note_position_replaces_the_curve_of_that_note_only() {
        let mut layer = PianoLayer::new(48_000.0);
        layer.touch = VelocityTouch::Light;
        layer.set_note_positions(60, Some([10, 20, 30]));
        assert_eq!(layer.touch_curve_for(60), TouchCurve::At(30));
        assert_eq!(layer.touch_curve_for(60).velocity_position(1), 30);
        assert_eq!(layer.touch_curve_for(61), TouchCurve::Light);
        layer.firmware_touch = false;
        assert_eq!(
            layer.touch_curve_for(60),
            TouchCurve::At(20),
            "Medium plays"
        );
        layer.set_note_positions(60, None);
        assert_eq!(layer.touch_curve_for(60), TouchCurve::Medium);
    }

    /// A layer with a level model, and the amplitude of the voice it plays for note 60.
    fn struck(positions: Option<[u8; 3]>, soft: bool) -> (PianoLayer, f32) {
        let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 4800], 48_000.0);
        sound.firmware_level = NpnoLevel::parse(&test_image(60, &[(0, 0, 0)], 0)).map(Arc::new);
        let mut layer = PianoLayer::new(48_000.0);
        layer.set_sound(Some(Arc::new(sound)));
        if soft {
            layer.set_soft_pedal(true, 64);
        }
        layer.set_note_positions(60, positions);
        layer.note_on_with_gain(60, 40, 1.0);
        let amp = layer
            .voices
            .iter()
            .find(|v| v.active)
            .map_or(0.0, |v| v.amp);
        (layer, amp)
    }

    #[test]
    fn the_position_changes_the_level_that_plays() {
        let by_velocity = struck(None, false).1;
        assert!(struck(Some([0, 0, 0]), false).1 > by_velocity);
        assert!(struck(Some([200, 200, 200]), false).1 < by_velocity);
    }

    #[test]
    fn the_soft_pedal_drops_the_position() {
        let (layer, amp) = struck(Some([0, 0, 0]), true);
        assert_eq!(layer.note_positions(60), None);
        assert_eq!(amp, struck(None, true).1);
    }

    #[test]
    fn a_voice_keeps_its_positions_and_a_direct_note_on_clears_them() {
        let (mut layer, _) = struck(Some([10, 20, 30]), false);
        layer.note_on(60, 40);
        assert_eq!(layer.note_positions(60), None);
        assert!(layer
            .voices
            .iter()
            .any(|v| v.active && v.struck_positions == Some([10, 20, 30])));
    }
}
