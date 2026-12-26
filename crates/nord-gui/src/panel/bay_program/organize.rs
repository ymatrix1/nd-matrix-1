//! Organize (Shift+Program 3, manual OS v1.6x p.45-46): Swap and Move programs in the in-memory
//! library.
//!
//! Flow on the Program Organize page: the PROGRAM dial picks a location, Swap or Move remembers
//! it as the source, the dial then picks the destination, Ok runs the operation (Swap
//! interchanges the two programs, Move inserts the source at the destination and shifts the
//! programs in between by one; see `nord_core::library_ops`), Undo takes back the last one.
//! Memory Protect blocks Ok and Undo like it blocks STORE (manual p.57).
//!
//! Each location is a [`Cell`]: the program the user stored there and/or the archive entry that
//! the opened `.ns4b` keeps there. Cells move as a whole, so Export backup (`library/export.rs`)
//! can write the new layout.

use super::store::{ProgLoc, UserLibrary, UserProgram, TOTAL};
use nord_core::library_ops::{OrganizeOp, OrganizeUndo};

/// What one program location holds.
#[derive(Debug, Clone, Default)]
pub struct Cell {
    /// Program stored with STORE (overrides the archive entry on export).
    pub user: Option<UserProgram>,
    /// Entry path of the archive's program at this location.
    pub factory: Option<String>,
}

impl UserLibrary {
    /// Records which archive entry sits at which location (`flat index, entry path`). Returns
    /// `true` when the layout changed; Undo history is dropped then.
    pub fn set_factory(&mut self, slots: &[(u16, String)]) -> bool {
        let new: std::collections::BTreeMap<u16, String> =
            slots.iter().filter(|(i, _)| *i < TOTAL).cloned().collect();
        let changed = new != self.factory;
        self.factory = new;
        changed
    }

    /// An archive layout is known (a `.ns4b` was opened).
    pub fn has_factory_layout(&self) -> bool {
        !self.factory.is_empty()
    }

    /// Archive entry at `loc`.
    pub fn factory_at(&self, loc: ProgLoc) -> Option<&str> {
        self.factory.get(&loc.index()).map(String::as_str)
    }

    fn cells_at(&self, i: u16) -> Cell {
        Cell {
            user: self.programs.get(&i).cloned(),
            factory: self.factory.get(&i).cloned(),
        }
    }

    /// All [`TOTAL`] locations in order.
    pub fn cells(&self) -> Vec<Cell> {
        (0..TOTAL).map(|i| self.cells_at(i)).collect()
    }
}

/// Organize progress of the Program area.
#[derive(Debug, Default)]
pub struct OrganizeFlow {
    /// Swap or Move chosen, with the source location picked by the dial at that moment.
    pub pending: Option<(OrganizeOp, ProgLoc)>,
    undo: OrganizeUndo<Cell>,
    /// The Preset Organize page (`organize_presets.rs`).
    pub preset: super::organize_presets::PresetOrganizeFlow,
}

impl OrganizeFlow {
    /// Library or archive layout changed by other means: forget the Undo state.
    pub fn reset(&mut self) {
        self.pending = None;
        self.undo.clear();
        self.preset.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_archive_layout_changes_only_when_the_entries_do() {
        let mut lib = UserLibrary::default();
        assert!(!lib.has_factory_layout());
        let slots = [(1u16, "Program/Bank A/One.ns4p".to_string())];
        assert!(lib.set_factory(&slots));
        assert!(!lib.set_factory(&slots));
        assert_eq!(
            lib.factory_at(ProgLoc::from_index(1)),
            Some(slots[0].1.as_str())
        );
        assert_eq!(lib.cells()[1].factory, Some(slots[0].1.clone()));
    }
}
