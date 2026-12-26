//! Per-layer values the Modern UI Organ and Piano bays show (manual p.18, p.23).
//!
//! `Stage4PanelState` and `ModernUiState` hold one set of Organ and Piano control values: they
//! describe layer A and follow program loads. Layer B keeps its own copy in `ModernUiState`, so a
//! control moved while B has the focus changes B (the edits carry the layer) and shows B's value
//! afterwards. A program load fills layer B (`program_mirror.rs`).

use super::state::ModernUiState;
use crate::panel::Stage4PanelState;
use nord_core::cbin::piano_preset::timbre_bits;
use nord_core::cbin::{OrganPresetDecoded, PianoLayerDecoded};
use nord_core::organ::{OrganModel, ScannerMode};
use nord_core::piano::{PianoCategory, PianoTimbre, VelocityTouch};

/// Organ controls that belong to one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrganView {
    pub drawbars: [u8; 9],
    pub scanner_on: bool,
    pub scanner_mode: ScannerMode,
    pub perc_on: bool,
    pub perc_soft: bool,
    pub perc_fast: bool,
    pub perc_third: bool,
    pub octave: i8,
    /// ORGAN MODEL of the layer and its B3 Bass flavour (the MODEL LEDs).
    pub model: OrganModel,
    pub b3_bass: bool,
}

impl OrganView {
    /// Layer A: the panel state's fields.
    pub fn from_state(s: &Stage4PanelState) -> Self {
        Self {
            drawbars: s.organ_drawbars,
            scanner_on: s.scanner_on,
            scanner_mode: s.scanner_mode,
            perc_on: s.perc_on,
            perc_soft: s.perc_soft,
            perc_fast: s.perc_fast,
            perc_third: s.perc_third,
            octave: s.organ_octave,
            model: s.organ_model,
            b3_bass: s.organ_ui.b3_bass,
        }
    }

    /// Layer B of a loaded Organ block.
    pub fn from_decoded_b(o: &OrganPresetDecoded) -> Self {
        let on = o.vibrato_on_b;
        let mode = o.scanner_mode(true);
        Self {
            drawbars: o.drawbars_b,
            scanner_on: on,
            scanner_mode: mode,
            perc_on: o.percussion_on_b,
            perc_soft: o.percussion_soft_b,
            perc_fast: o.percussion_fast_b,
            perc_third: o.percussion_third_b,
            octave: o.layer_b_octave.clamp(-2, 2),
            model: o.model_b,
            b3_bass: o.b3_bass_b,
        }
    }

    /// Writes the values back into the panel state (layer A).
    pub fn store(&self, s: &mut Stage4PanelState) {
        s.organ_drawbars = self.drawbars;
        s.scanner_on = self.scanner_on;
        s.scanner_mode = self.scanner_mode;
        s.perc_on = self.perc_on;
        s.perc_soft = self.perc_soft;
        s.perc_fast = self.perc_fast;
        s.perc_third = self.perc_third;
        s.organ_octave = self.octave;
        s.organ_model = self.model;
        s.organ_ui.b3_bass = self.b3_bass;
    }

    /// Vibrato / Chorus mode to send: `Off` when the layer's VIB/CHORUS is off, and a layer that is
    /// on with no type yet gets the first chorus (`C3`).
    pub fn scanner_edit_mode(&self) -> ScannerMode {
        match (self.scanner_on, self.scanner_mode) {
            (false, _) => ScannerMode::Off,
            (true, ScannerMode::Off) => ScannerMode::C3,
            (true, m) => m,
        }
    }
}

impl Default for OrganView {
    /// The defaults of an untouched panel, which equal the engine's.
    fn default() -> Self {
        Self::from_state(&Stage4PanelState::default())
    }
}

/// Piano controls that belong to one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PianoView {
    pub octave: i8,
    pub soft_release: bool,
    pub dyn_comp: u8,
    pub unison: u8,
    /// STRING RES and PED NOISE of the layer.
    pub string_res: bool,
    pub pedal_noise: bool,
    /// PIANO SELECT type, TIMBRE and KB TOUCH of the layer.
    pub category: PianoCategory,
    pub timbre: PianoTimbre,
    /// Clav pick-up EQ rocker (bit 0 Soft, 1 Treble, 2 Brilliant), see [`Self::rocker_bits`].
    pub rocker: u8,
    pub touch: VelocityTouch,
}

impl PianoView {
    /// Layer A: the panel state's octave and the Modern UI state's flags.
    pub fn from_state(s: &Stage4PanelState, m: &ModernUiState) -> Self {
        Self {
            octave: s.piano_octave,
            soft_release: m.piano_soft_rel,
            dyn_comp: m.piano_dyn_comp,
            unison: m.piano_unison,
            string_res: s.string_res,
            pedal_noise: s.pedal_noise,
            category: s.piano_cat,
            timbre: s.piano_timbre,
            rocker: s.piano_ui.clav_timbre,
            touch: s.piano_touch,
        }
    }

    /// The rocker value the engine plays and an export writes: the kept one while it agrees with
    /// the TIMBRE choice, else the canonical value of that choice.
    pub fn rocker_bits(&self) -> u8 {
        timbre_bits(self.timbre, Some(self.rocker)) as u8
    }

    /// Layer B or A of a loaded Piano block.
    pub fn from_decoded(d: &PianoLayerDecoded) -> Self {
        Self {
            octave: d.octave.clamp(-2, 2),
            soft_release: d.soft_release,
            dyn_comp: d.dyn_comp.min(3),
            unison: d.unison.min(3),
            string_res: d.string_res,
            pedal_noise: d.pedal_noise,
            category: d.category,
            timbre: d.timbre,
            rocker: timbre_bits(d.timbre, d.timbre_raw) as u8,
            touch: d.touch,
        }
    }

    /// Writes the values back (layer A).
    pub fn store(&self, s: &mut Stage4PanelState, m: &mut ModernUiState) {
        s.piano_octave = self.octave;
        m.piano_soft_rel = self.soft_release;
        m.piano_dyn_comp = self.dyn_comp;
        m.piano_unison = self.unison;
        s.string_res = self.string_res;
        s.pedal_noise = self.pedal_noise;
        s.piano_cat = self.category;
        s.piano_timbre = self.timbre;
        s.piano_ui.clav_timbre = self.rocker;
        s.piano_touch = self.touch;
    }
}

impl Default for PianoView {
    /// Engine defaults (`PianoLayer::new`): no octave shift, soft release off, dyn comp off, no
    /// unison, String Res and Pedal Noise on, and the panel's type, timbre and touch.
    fn default() -> Self {
        let s = Stage4PanelState::default();
        Self {
            octave: 0,
            soft_release: false,
            dyn_comp: 0,
            unison: 0,
            string_res: true,
            pedal_noise: true,
            category: s.piano_cat,
            timbre: s.piano_timbre,
            rocker: s.piano_ui.clav_timbre,
            touch: s.piano_touch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_clav_rocker_reaches_the_panel_state() {
        let mut d = nord_core::cbin::ProgramDecoded::default().piano.layer_a;
        d.timbre_raw = Some(6);
        d.timbre = nord_core::cbin::piano_preset::timbre_of_raw(6);
        let view = PianoView::from_decoded(&d);
        assert_eq!(view.rocker_bits(), 6);
        let mut s = Stage4PanelState::default();
        let mut m = ModernUiState::new(true);
        view.store(&mut s, &mut m);
        assert_eq!(PianoView::from_state(&s, &m).rocker_bits(), 6);
        // another TIMBRE choice replaces the rocker value
        let mut changed = view;
        changed.timbre = PianoTimbre::Soft;
        assert_eq!(changed.rocker_bits(), 1);
    }

    #[test]
    fn organ_view_round_trips_through_the_panel_state() {
        let mut s = Stage4PanelState::default();
        let mut v = OrganView::from_state(&s);
        assert_eq!(v, OrganView::default());
        v.drawbars[3] = 5;
        v.octave = -1;
        v.perc_on = !v.perc_on;
        v.store(&mut s);
        assert_eq!(s.organ_drawbars[3], 5);
        assert_eq!(OrganView::from_state(&s), v);
    }

    #[test]
    fn scanner_mode_follows_the_layer_flag() {
        let mut v = OrganView {
            scanner_on: false,
            ..OrganView::default()
        };
        assert_eq!(v.scanner_edit_mode(), ScannerMode::Off);
        v.scanner_on = true;
        v.scanner_mode = ScannerMode::Off;
        assert_eq!(v.scanner_edit_mode(), ScannerMode::C3);
        v.scanner_mode = ScannerMode::V2;
        assert_eq!(v.scanner_edit_mode(), ScannerMode::V2);
    }

    #[test]
    fn model_and_type_round_trip_and_load_from_decoded() {
        let mut s = Stage4PanelState::default();
        let mut v = OrganView::from_state(&s);
        v.model = OrganModel::Vox;
        v.b3_bass = true;
        v.store(&mut s);
        assert_eq!(s.organ_model, OrganModel::Vox);
        assert!(s.organ_ui.b3_bass);
        let mut o = OrganPresetDecoded::default();
        o.model_b = OrganModel::Farfisa;
        o.drawbars_b = [1; 9];
        o.layer_b_octave = 7;
        let b = OrganView::from_decoded_b(&o);
        assert_eq!(
            (b.model, b.drawbars, b.octave),
            (OrganModel::Farfisa, [1; 9], 2)
        );
        let d = PianoLayerDecoded {
            category: PianoCategory::Clav,
            touch: VelocityTouch::Heavy,
            dyn_comp: 9,
            ..Default::default()
        };
        let p = PianoView::from_decoded(&d);
        assert_eq!(
            (p.category, p.touch, p.dyn_comp),
            (PianoCategory::Clav, VelocityTouch::Heavy, 3)
        );
    }

    #[test]
    fn piano_view_round_trips_through_both_states() {
        let mut s = Stage4PanelState::default();
        let mut m = ModernUiState::new(true);
        let mut v = PianoView::from_state(&s, &m);
        v.octave = 1;
        v.unison = 2;
        v.soft_release = !v.soft_release;
        v.store(&mut s, &mut m);
        assert_eq!(PianoView::from_state(&s, &m), v);
        assert_eq!(m.piano_unison, 2);
    }
}
