//! Per-frame housekeeping of the Program area: time, external program changes, snapshot replies,
//! MIDI activity LEDs, list debounce, SET KEY from the keybed.

use crate::panel::ui_state::ProgramUi;

impl ProgramUi {
    /// Catches up when another part of the app (Prev/Next, the browser, a dropped file) loaded a
    /// program: stepping starts from it, and Live Mode ends without saving, since the engine no
    /// longer holds the Live slot's program.
    pub fn follow_panel(&mut self, prog_id: &str, program_seq: u32) {
        if prog_id != self.last_prog_id || program_seq != self.last_program_seq {
            let _ = self.live.leave();
            if let Some(loc) = super::store::ProgLoc::parse(prog_id) {
                self.loc = loc;
                self.browse = loc;
            }
            self.note_panel(prog_id, program_seq);
        }
    }

    /// Records the panel program this area already accounts for (its own loads).
    pub fn note_panel(&mut self, prog_id: &str, program_seq: u32) {
        self.last_prog_id = prog_id.to_string();
        self.last_program_seq = program_seq;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_loaded_elsewhere_moves_the_location() {
        let mut u = ProgramUi::default();
        u.follow_panel("C:45", 1);
        assert_eq!(u.loc.label(), "C:45");
        assert_eq!(u.browse, u.loc);
    }
}
