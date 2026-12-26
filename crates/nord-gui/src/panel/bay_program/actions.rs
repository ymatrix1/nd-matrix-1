//! Button actions of the Program area: what each inventory id does once the gesture is resolved.
//!
//! `activate` takes the *resolved* id (the shifted id for a shifted press, e.g. `program.undo`
//! for Shift+Solo) and the trigger, and returns the commands to send.

use super::store::{PendingSnapshot, UserProgram};
use crate::panel::ui_state::ProgramUi;

impl ProgramUi {
    /// Takes every snapshot reply that arrived (STORE, Live slot and preset saves).
    pub fn accept_replies(&mut self) {
        while let Ok((ticket, state)) = self.reply_rx.try_recv() {
            self.accept_snapshot(ticket, state);
        }
    }

    /// Resolves a snapshot reply into the in-memory library.
    pub fn accept_snapshot(&mut self, ticket: u32, state: Box<nord_core::engine::ProgramState>) {
        let Some(pos) = self.pending.iter().position(|(t, _)| *t == ticket) else {
            return;
        };
        match self.pending.remove(pos).1 {
            PendingSnapshot::Bank {
                loc,
                name,
                category,
            } => {
                self.library.put(
                    loc,
                    UserProgram {
                        name,
                        category,
                        state,
                    },
                );
                self.mark_clean(); // STORE clears the boxed `E`
            }
            PendingSnapshot::Live(slot) => self.library.put_live(slot, state),
            PendingSnapshot::Preset { kind, loc, name } => {
                self.accept_preset_snapshot(kind, loc, name, state);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::engine::Stage4Engine;

    #[test]
    fn a_live_snapshot_reply_lands_in_its_slot_once() {
        let mut u = ProgramUi::default();
        u.pending.push((7, PendingSnapshot::Live(1)));
        let state = Stage4Engine::new(48_000.0).capture_state();
        u.accept_snapshot(7, state);
        assert!(u.pending.is_empty());
        assert!(u.library.live(1).is_some());
    }
}
