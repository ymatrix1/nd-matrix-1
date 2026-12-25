//! Organ logic of the classic panel: per-layer accessors over the panel state, ON tap, clamps.
//!
//! Layer A keeps its values in the existing `Stage4PanelState` fields (so `apply_program` keeps
//! working); layer B uses `OrganUi`.

use super::prelude::*;

/// Octave shift after a press, clamped to the engine range `-2..=2`.
pub(super) fn step_octave(cur: i8, up: bool) -> i8 {
    (cur + if up { 1 } else { -1 }).clamp(-2, 2)
}

impl Stage4PanelState {
    /// Section ON LED: lit while any organ layer is active.
    pub(super) fn organ_section_on(&self) -> bool {
        self.organ_a_active || self.organ_b_active
    }

    /// ON tap (manual p.18): switch the whole Organ section off, or bring back the layers it
    /// had. Returns which layers changed so the caller can send their enable state.
    pub(super) fn organ_on_tap(&mut self) -> [bool; 2] {
        let before = [self.organ_a_active, self.organ_b_active];
        if self.organ_section_on() {
            self.organ_ui.restore_layers = u8::from(before[0]) | (u8::from(before[1]) << 1);
            self.organ_a_active = false;
            self.organ_b_active = false;
        } else {
            let r = self.organ_ui.restore_layers & 0b11;
            let r = if r == 0 { 0b01 } else { r };
            self.organ_a_active = r & 1 != 0;
            self.organ_b_active = r & 2 != 0;
            self.organ_ui.focus_layer = r.trailing_zeros() as usize;
        }
        [
            before[0] != self.organ_a_active,
            before[1] != self.organ_b_active,
        ]
    }

    pub(super) fn organ_octave_of(&self, layer: usize) -> i8 {
        if layer == 0 {
            self.organ_octave
        } else {
            self.organ_ui.octave_b
        }
    }

    pub(super) fn set_organ_octave(&mut self, layer: usize, v: i8) {
        if layer == 0 {
            self.organ_octave = v;
        } else {
            self.organ_ui.octave_b = v;
        }
    }

    /// `(type, ON)` of a layer's vibrato/chorus.
    pub(super) fn organ_vib_of(&self, layer: usize) -> (ScannerMode, bool) {
        if layer == 0 {
            (self.scanner_mode, self.scanner_on)
        } else {
            (self.organ_ui.vib_type_b, self.organ_ui.vib_on_b)
        }
    }

    pub(super) fn set_organ_vib(&mut self, layer: usize, mode: ScannerMode, on: bool) {
        if layer == 0 {
            self.scanner_mode = mode;
            self.scanner_on = on;
        } else {
            self.organ_ui.vib_type_b = mode;
            self.organ_ui.vib_on_b = on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_clamp() {
        assert_eq!(step_octave(2, true), 2);
        assert_eq!(step_octave(-2, false), -2);
        assert_eq!(step_octave(0, true), 1);
    }

    #[test]
    fn layer_accessors_split_a_and_b() {
        let mut s = Stage4PanelState::default();
        s.set_organ_octave(0, 1);
        s.set_organ_octave(1, -2);
        assert_eq!((s.organ_octave_of(0), s.organ_octave_of(1)), (1, -2));
        s.set_organ_vib(1, ScannerMode::V3, true);
        assert_eq!(s.organ_vib_of(1), (ScannerMode::V3, true));
        assert_eq!(s.organ_vib_of(0), (ScannerMode::C3, false));
    }

    #[test]
    fn on_tap_switches_the_section_off_and_restores_the_same_layers() {
        let mut s = Stage4PanelState {
            organ_b_active: true,
            ..Default::default()
        };
        assert!(s.organ_section_on());
        assert_eq!(s.organ_on_tap(), [true, true]);
        assert!(!s.organ_section_on());
        assert_eq!(s.organ_on_tap(), [true, true]);
        assert!(s.organ_a_active && s.organ_b_active);
        s.organ_a_active = false;
        assert_eq!(s.organ_on_tap(), [false, true]);
        assert_eq!(s.organ_on_tap(), [false, true]);
        assert!(!s.organ_a_active && s.organ_b_active);
        assert_eq!(s.organ_ui.focus_layer, 1);
    }

    #[test]
    fn on_tap_with_nothing_remembered_brings_back_layer_a() {
        let mut s = Stage4PanelState {
            organ_a_active: false,
            ..Default::default()
        };
        s.organ_ui.restore_layers = 0;
        assert_eq!(s.organ_on_tap(), [true, false]);
        assert!(s.organ_a_active);
    }
}
