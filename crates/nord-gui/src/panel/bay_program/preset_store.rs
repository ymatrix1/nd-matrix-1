//! STORE of a section preset into the Preset Library (manual OS v1.6x p.42).
//!
//! Flow: STORE, then the ORGAN / PIANO / SYNTH button of the Preset Library ("Store Preset To"),
//! the dial and PAGE / BANK buttons pick the location, STORE confirms. Also: a Preset Library
//! button first, then STORE. STORE AS names the preset first, like a program. Memory Protect
//! blocks the write like it does for programs.
//!
//! The preset is taken from the DSP thread as a program snapshot (`ProgramEdit::Snapshot`) and
//! kept in the in-memory library (`preset_user.rs`); Export backup writes it into a copy of the
//! `.ns4b`. The capacity of a section is `PresetSection::capacity` (ASSUMED, see
//! `backup_presets.rs`); the display text of the screen is ASSUMED too: only the title "Store
//! Preset To" is in the manual.

use super::model::PresetKind;

use super::preset_user::UserPreset;
use crate::panel::ui_state::ProgramUi;
use nord_core::engine::ProgramState;

impl ProgramUi {
    /// The snapshot of a preset STORE arrived: the preset goes into the library.
    pub(super) fn accept_preset_snapshot(
        &mut self,
        kind: PresetKind,
        loc: u16,
        name: String,
        state: Box<ProgramState>,
    ) {
        let section = kind.section();
        let presets = &mut self.library.presets;
        let base = presets.loaded(section).and_then(|e| presets.base_entry(e));
        let preset = UserPreset {
            name,
            section,
            state,
            base,
        };
        presets.store_user(loc, preset);
        self.organize.preset.reset(); // the cells changed under the Undo snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::PresetSection;
    use nord_core::engine::Stage4Engine;

    #[test]
    fn a_preset_snapshot_is_stored_at_its_location_under_its_section() {
        let mut u = ProgramUi::default();
        let state = Stage4Engine::new(48_000.0).capture_state();
        u.accept_preset_snapshot(PresetKind::Organ, 3, "B3".into(), state);
        assert_eq!(
            u.library.presets.occupied(PresetSection::Organ),
            [3],
            "stored"
        );
    }
}
