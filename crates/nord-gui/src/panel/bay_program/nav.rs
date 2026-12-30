//! Program navigation: dial, PAGE/BANK, Program buttons 1-8, soft buttons, Live Mode, NUM PAD.
//!
//! Every method returns the `AudioCommand`s the panel must send; none touches the engine.

use super::catalog::{display_name, LoadRequest};
use super::model::Screen;
use super::store::{PendingSnapshot, ProgLoc};
use crate::audio::{AudioCommand, ProgramEdit};
use crate::panel::ui_state::ProgramUi;

pub(super) fn cmd(e: ProgramEdit) -> AudioCommand {
    AudioCommand::Program(e)
}

/// Name the display shows for an unused program location.
///
/// VERIFIED: the firmware holds this string (`test_the_empty_name_and_the_import_title_are_firmware_strings`
/// in `tools/tests/test_verified_fw_ui_values.py`).
/// EMPIRICAL: `G:82` shows it in the DSoundman beginners video (`9OQdETpuIE8`, 19:35).
pub const EMPTY_NAME: &str = "<empty>";

impl ProgramUi {
    /// Load the program at `loc`: a stored user program, else the backup-library entry at the
    /// same position (ASSUMED mapping: location index = position in the sorted archive list).
    pub fn select_loc(&mut self, loc: ProgLoc) -> Vec<AudioCommand> {
        // A new selection retires an older "selected by a received Program Change" mark whose load
        // never came; `apply_program_change` sets it again after this call.
        self.quiet_pc = None;
        self.recall_seq = crate::panel::ui_state::next_order();
        self.loc = loc;
        self.browse = loc;
        self.preset_name = false; // manual p.42: reset when a Program is loaded
        self.mark_clean();
        self.extern_led_until = self.now_ms.saturating_add(700);
        if let Some(p) = self.library.get(loc) {
            self.title = p.name.clone();
            return vec![cmd(ProgramEdit::Recall(p.state.clone()))];
        }
        // The archive layout (header locations, moved by Organize) wins over the sorted catalog.
        let entry = if self.library.has_factory_layout() {
            self.library.factory_at(loc)
        } else {
            self.catalog
                .programs
                .get(usize::from(loc.index()))
                .map(String::as_str)
        };
        match entry {
            Some(entry) => {
                self.title = display_name(entry);
                self.requests.push(LoadRequest::Program(entry.to_string()));
            }
            None => self.title = EMPTY_NAME.to_string(),
        }
        Vec::new()
    }

    /// The Live slots `filled` were replaced from a backup. A save still in flight for one of
    /// them is dropped, and the active slot, when it is one, is recalled so that the next save
    /// does not write the old sound over it.
    pub fn live_slots_replaced(&mut self, filled: &[u8]) -> Vec<AudioCommand> {
        self.pending
            .retain(|(_, p)| !matches!(p, PendingSnapshot::Live(slot) if filled.contains(slot)));
        let active = self.live.slot().filter(|slot| filled.contains(slot));
        let Some(state) = active.and_then(|slot| self.library.live(slot)) else {
            return Vec::new();
        };
        let state = Box::new(state.clone());
        self.recall_seq = crate::panel::ui_state::next_order();
        vec![cmd(ProgramEdit::Recall(state))]
    }

    /// Ends Live Mode before a bank program is loaded, saving the slot being left.
    pub(super) fn leave_live(&mut self) -> Vec<AudioCommand> {
        let mut out = Vec::new();
        if self.live.is_active() {
            self.live.edited();
            if let Some(slot) = self.live.leave() {
                out.push(cmd(self.request_snapshot(PendingSnapshot::Live(slot))));
            }
        }
        out
    }

    /// Live Mode: pick slot `n` (1..=8), saving the slot being left.
    pub(super) fn live_select(&mut self, n: u8) -> Vec<AudioCommand> {
        self.live_armed = false;
        self.live.edited(); // ASSUMED: bays do not report edits yet, so every switch saves
        self.recall_seq = crate::panel::ui_state::next_order();
        let mut out = Vec::new();
        if let Some(slot) = self.live.select(n) {
            out.push(cmd(self.request_snapshot(PendingSnapshot::Live(slot))));
        }
        self.screen = Screen::Home;
        self.title = format!("Live {n}");
        if let Some(state) = self.library.live(n - 1) {
            out.push(cmd(ProgramEdit::Recall(Box::new(state.clone()))));
        }
        // Manual p.56: a Live slot sends Bank Select (MSB 1) and Program Change.
        if self.preset_pc {
            out.push(AudioCommand::SendProgramChange {
                bank_msb: 1,
                bank_lsb: 0,
                program: n - 1,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_slot_is_announced_with_the_opt_in_and_not_echoed() {
        let sent = |cmds: &[AudioCommand]| {
            cmds.iter().any(|c| {
                matches!(
                    c,
                    AudioCommand::SendProgramChange {
                        bank_msb: 1,
                        bank_lsb: 0,
                        program: 2
                    }
                )
            })
        };
        let mut u = ProgramUi::default();
        assert!(!sent(&u.live_select(3)), "off by default");
        u.preset_pc = true;
        assert!(sent(&u.live_select(3)));
        let cmds = u.apply_program_change(nord_core::engine::ProgramRequest {
            bank_msb: 1,
            bank_lsb: 0,
            program: 2,
            bank_selected: true,
        });
        assert!(!sent(&cmds), "selected over MIDI");
    }

    #[test]
    fn replacing_the_active_live_slot_recalls_it_and_drops_its_pending_save() {
        let mut u = ProgramUi::default();
        u.live_select(3);
        let state = nord_core::engine::Stage4Engine::new(48_000.0).capture_state();
        u.library.put_live(2, state);
        u.pending.push((1, PendingSnapshot::Live(2)));
        u.pending.push((2, PendingSnapshot::Live(5)));
        let cmds = u.live_slots_replaced(&[2]);
        assert!(matches!(
            cmds.as_slice(),
            [AudioCommand::Program(ProgramEdit::Recall(_))]
        ));
        assert_eq!(
            u.pending.len(),
            1,
            "only the replaced slot's save is dropped"
        );
        assert!(
            u.live_slots_replaced(&[0]).is_empty(),
            "not the active slot"
        );
    }

    #[test]
    fn an_empty_location_says_so_and_sends_nothing() {
        let mut u = ProgramUi::default();
        let loc = ProgLoc::from_index(5);
        assert!(u.select_loc(loc).is_empty());
        assert_eq!((u.loc, u.title.as_str()), (loc, EMPTY_NAME));
    }
}
