//! Preset Organize (Shift+Program 3, page 2, manual OS v1.6x p.45-46): Swap and Move Preset
//! Library entries, same flow as the Program page (`organize.rs`).
//!
//! The manual says presets are organized "in just the same way". It does not say how the
//! section is chosen or how a location is written, so (ASSUMED): Shift + PROGRAM dial steps the
//! section Organ / Piano / Synth, the dial moves the location pointer, and a location reads
//! `bank:position` like the preset ids on the display (`1:05`, manual p.42).
//!
//! The in-memory model holds the entry that sits at each location of each section
//! ([`PresetLibrary`]): an archive entry path, or the virtual path of a preset stored with STORE
//! (`preset_user.rs`). Export backup (`library/export.rs`) writes the new order.

use super::catalog::display_name;
use nord_core::cbin::PresetSection;
use nord_core::library_ops::{OrganizeOp, OrganizeUndo};
use std::collections::BTreeMap;

fn slot(section: PresetSection) -> usize {
    PresetSection::ALL
        .iter()
        .position(|s| *s == section)
        .unwrap_or(0)
}

/// The archive entries of the Preset Library by section and flat location.
#[derive(Debug, Clone, Default)]
pub struct PresetLibrary {
    pub(super) slots: [BTreeMap<u16, String>; 3],
    /// Presets stored with STORE, by their virtual entry path (see `preset_user.rs`).
    pub(super) user: BTreeMap<String, super::preset_user::UserPreset>,
    /// Entry last loaded into each section: the base a stored preset is patched onto.
    pub(super) loaded: [Option<String>; 3],
    /// Serial of the next stored preset (keeps virtual paths unique).
    pub(super) serial: u32,
}

impl PresetLibrary {
    /// Records which entry sits at which location of `section` (`flat index, entry path`).
    /// Returns `true` when the layout changed.
    pub fn set_factory(&mut self, section: PresetSection, slots: &[(u16, String)]) -> bool {
        let new: BTreeMap<u16, String> = slots
            .iter()
            .filter(|(i, _)| *i < section.capacity())
            .cloned()
            .collect();
        let changed = new != self.slots[slot(section)];
        self.slots[slot(section)] = new;
        self.drop_unreferenced();
        changed
    }

    /// Entry path at flat location `i` of `section`.
    pub fn entry_at(&self, section: PresetSection, i: u16) -> Option<&str> {
        self.slots[slot(section)].get(&i).map(String::as_str)
    }

    /// Preset name at a location, as the display shows it.
    pub fn name_at(&self, section: PresetSection, i: u16) -> Option<String> {
        self.entry_at(section, i).map(display_name)
    }

    /// All locations of `section` in order (`capacity` cells).
    pub fn cells(&self, section: PresetSection) -> Vec<Option<String>> {
        (0..section.capacity())
            .map(|i| self.slots[slot(section)].get(&i).cloned())
            .collect()
    }
}

/// Preset Organize progress: the chosen operation with its source location, and one Undo level
/// per section.
#[derive(Debug, Default)]
pub struct PresetOrganizeFlow {
    pub pending: Option<(OrganizeOp, u16)>,
    undo: [OrganizeUndo<Option<String>>; 3],
}

impl PresetOrganizeFlow {
    /// Library layout changed by other means: forget the Undo state.
    pub fn reset(&mut self) {
        self.pending = None;
        for u in &mut self.undo {
            u.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_entries_sit_at_their_locations() {
        let mut lib = PresetLibrary::default();
        let slots = [(2u16, "Organ Preset/Bank 1/B3.ns4o".to_string())];
        assert!(lib.set_factory(PresetSection::Organ, &slots));
        assert_eq!(lib.name_at(PresetSection::Organ, 2).as_deref(), Some("B3"));
        assert_eq!(lib.cells(PresetSection::Organ)[2], Some(slots[0].1.clone()));
        assert!(lib.cells(PresetSection::Synth)[2].is_none());
    }
}
