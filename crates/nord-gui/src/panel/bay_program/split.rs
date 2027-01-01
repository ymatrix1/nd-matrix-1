//! Keyboard Split screen state (manual p.15, p.39): Note and xFade rows, Low/Mid/High points.

use crate::audio::SplitCfg;
use nord_core::morph::CrossfadeWidth;

/// Focused row of the Keyboard Split screen (soft button 1 toggles it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitRow {
    #[default]
    Note,
    Xfade,
}

/// Note name in the display, Nord octave numbering (60 = C4).
pub fn note_name(note: u8) -> String {
    const N: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", N[usize::from(note % 12)], i32::from(note / 12) - 1)
}

/// UI state of the split function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitUi {
    /// SPLIT ON/SET state.
    pub on: bool,
    pub enabled: [bool; 3],
    pub notes: [u8; 3],
    pub xfade: [CrossfadeWidth; 3],
    pub row: SplitRow,
    /// Selected point `0..3` (Low, Mid, High).
    pub point: usize,
    /// SET KEY pressed: the next key played or clicked sets the selected split point.
    pub set_key_armed: bool,
}

impl Default for SplitUi {
    fn default() -> Self {
        Self {
            on: false,
            // VERIFIED (`docs/research/arm-edit-params.csv`, `bank0_CODE.bin@0xC02D8370`,
            // `tools/verify_gui_panel_provenance.py`): `Edt_Com_kSplitEnabled` def=0,
            // `EnabledLow/Mid/High` def=0/1/0, `WidthLow/Mid/High` def=0, `PointFocus` def=1,
            // `PosLow` def=1 (`SPLIT_NOTES[1]` = 41, F2), `PosMid` def=4 (`SPLIT_NOTES[4]` = 60,
            // C4), and `PosHigh` def=7 (`SPLIT_NOTES[7]` = 77, F5).
            enabled: [false, true, false],
            notes: [41, 60, 77],
            xfade: [
                CrossfadeWidth::Off,
                CrossfadeWidth::Off,
                CrossfadeWidth::Off,
            ],
            row: SplitRow::Note,
            point: 1,
            set_key_armed: false,
        }
    }
}

impl SplitUi {
    /// Edit to send to the engine.
    pub fn cfg(&self) -> SplitCfg {
        SplitCfg {
            on: self.on,
            enabled: self.enabled,
            notes: self.notes,
            xfade: self.xfade,
        }
    }

    /// Seeds the screen from the loaded program: SPLIT state, point flags, keys and crossfades.
    /// The row, selected point and SET KEY state stay as they are.
    pub fn seed(&mut self, g: &nord_core::cbin::GlobalProgramDecoded) {
        self.on = g.split_enabled;
        self.enabled = g.split_zone_enabled;
        self.notes = g.split_points;
        self.xfade = g.split_crossfades;
    }

    /// SPLIT ON/SET pressed (also the Modern UI chip): toggles `on` only, so the notes, point
    /// flags and crossfades of the program stay as they are. Returns the edit to send.
    pub fn toggle_on(&mut self) -> SplitCfg {
        self.on = !self.on;
        self.cfg()
    }

    /// Modern UI chip text: the note names of the active points (`C3 · C4`), or `Split`.
    pub fn chip_label(&self) -> String {
        let names: Vec<String> = (0..3)
            .filter(|&i| self.enabled[i])
            .map(|i| note_name(self.notes[i]))
            .collect();
        if names.is_empty() {
            "Split".to_owned()
        } else {
            names.join(" \u{b7} ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_on_keeps_notes_flags_and_crossfades() {
        let mut s = SplitUi::default();
        s.notes = [41, 65, 89];
        s.enabled = [true, false, true];
        s.xfade = [
            CrossfadeWidth::Large,
            CrossfadeWidth::Off,
            CrossfadeWidth::Small,
        ];
        let on = s.toggle_on();
        assert!(on.on && s.on);
        assert_eq!(
            (on.notes, on.enabled, on.xfade),
            (s.notes, s.enabled, s.xfade)
        );
        assert_eq!(on.notes, [41, 65, 89]);
        assert_eq!(on.xfade[0], CrossfadeWidth::Large);
        assert!(!s.toggle_on().on);
        assert_eq!(s.notes, [41, 65, 89]);
    }

    #[test]
    fn seed_takes_the_program_points_so_the_toggle_keeps_them() {
        let mut g = nord_core::cbin::GlobalProgramDecoded::default();
        g.split_enabled = false;
        g.split_zone_enabled = [true, false, true];
        g.split_points = [41, 65, 89];
        g.split_crossfades = [
            CrossfadeWidth::Small,
            CrossfadeWidth::Off,
            CrossfadeWidth::Large,
        ];
        let mut s = SplitUi::default();
        s.seed(&g);
        let cfg = s.toggle_on();
        assert!(cfg.on);
        assert_eq!(cfg.enabled, [true, false, true]);
        assert_eq!(cfg.notes, [41, 65, 89]);
        assert_eq!(cfg.xfade, g.split_crossfades);
    }

    #[test]
    fn default_split_points_match_firmware() {
        let s = SplitUi::default();
        assert!(!s.on);
        assert_eq!(s.enabled, [false, true, false]);
        assert_eq!(s.notes, [41, 60, 77]);
        assert_eq!(s.point, 1);
    }

    #[test]
    fn chip_label_names_the_active_points() {
        let mut s = SplitUi::default();
        assert_eq!(s.chip_label(), "C4");
        s.enabled = [true, false, true];
        s.notes = [48, 60, 72];
        assert_eq!(s.chip_label(), "C3 \u{b7} C5");
        s.enabled = [false; 3];
        assert_eq!(s.chip_label(), "Split");
    }
}
