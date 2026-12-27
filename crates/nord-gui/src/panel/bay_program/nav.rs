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
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_location_says_so_and_sends_nothing() {
        let mut u = ProgramUi::default();
        let loc = ProgLoc::from_index(5);
        assert!(u.select_loc(loc).is_empty());
        assert_eq!((u.loc, u.title.as_str()), (loc, EMPTY_NAME));
    }
}
