//! The boxed `E` of the Program display: the program was edited since it was loaded or stored.
//!
//! EMPIRICAL: hardware shows a boxed `E` after the location once the sound is edited and clears
//! it after STORE and on load (DSoundman course: Program Locations 5:30 vs 6:20 and 6:30, manual
//! p.13; notes in `docs/research/dsoundman-course-findings.md`).
//!
//! The engine keeps no dirty flag (Undo only tracks the last undoable operation), so the panel
//! counts the sound edits it sends (`AudioHandle::edit_count`) and compares the count with its
//! value at the last load / store.

use crate::panel::ui_state::ProgramUi;

impl ProgramUi {
    /// A program was loaded or stored: edits so far no longer count.
    pub fn mark_clean(&mut self) {
        self.clean_pending = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marking_clean_is_pending_until_the_next_frame() {
        let mut u = ProgramUi::default();
        u.mark_clean();
        assert!(u.clean_pending);
    }
}
