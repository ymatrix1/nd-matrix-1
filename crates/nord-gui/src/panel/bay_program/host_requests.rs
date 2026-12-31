//! Requests from the audio thread that move the Program area: a Program Change received on the
//! Global channel and Program Up / Down from pedals and foot switches (manual p.56-57, p.60-61).
//!
//! The engine posts them into the telemetry mailbox (`nord_core::engine::HostRequests`); the
//! library poll (`library/poll.rs`) takes them once per frame and calls the methods below. Each
//! returns the `AudioCommand`s to send, like the other navigation methods.

use super::catalog::LoadRequest;
use super::store::{ProgLoc, PER_BANK, TOTAL};
use crate::audio::AudioCommand;
use crate::panel::ui_state::ProgramUi;
use nord_core::cbin::PresetSection;
use nord_core::engine::ProgramRequest;

/// Program numbers per Bank Select LSB step (a Program Change carries `0..=127`).
pub const PC_PER_LSB: u16 = 128;

/// What a received Program Change selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcTarget {
    /// A program location.
    Program(ProgLoc),
    /// Live slot `0..8`.
    Live(u8),
    /// Flat location in the Preset Library of a section.
    Preset(PresetSection, u16),
}

/// Bank Select MSB of the Preset Library banks (manual p.56).
pub fn preset_msb(section: PresetSection) -> u8 {
    match section {
        PresetSection::Synth => 2,
        PresetSection::Piano => 3,
        PresetSection::Organ => 4,
    }
}

/// Maps a Program Change to its target (manual p.56-57).
///
/// MSB 0 selects the Program bank, MSB 1 the Live bank, MSB 2 / 3 / 4 the Synth / Piano / Organ
/// Preset Library (acted on only with the opt-in of [`ProgramUi::preset_pc`]). A preset location
/// is `LSB * 128 + program` too, with LSB `0..=3` for Synth (8 banks of 64) and `0` for Piano and
/// Organ (manual p.57). The flat program location is
/// `LSB * 128 + program` (LSB `0..=3` for the Program bank, 512 locations). Total of 512
/// locations is `VERIFIED` against `Edt_Program_kPos` (`0..=511`) in
/// `docs/research/arm-edit-params.csv` (`tools/verify_gui_panel_provenance.py`); `ASSUMED`: the
/// manual gives the LSB range, not this arithmetic; it is the only layout in which the 512
/// locations of the standalone library fit LSB `0..=3` and `0..=127`. A Program Change with no
/// Bank Select before it acts in the currently selected 128-location bank `current`.
pub fn pc_target(req: ProgramRequest, current: ProgLoc) -> Option<PcTarget> {
    match req.bank_msb {
        0 => {
            let block = if req.bank_selected {
                u16::from(req.bank_lsb.min(3))
            } else {
                current.index() / PC_PER_LSB
            };
            let index = block * PC_PER_LSB + u16::from(req.program);
            (index < TOTAL).then(|| PcTarget::Program(ProgLoc::from_index(index)))
        }
        1 if req.program < 8 => Some(PcTarget::Live(req.program)),
        2..=4 => {
            let section = match req.bank_msb {
                2 => PresetSection::Synth,
                3 => PresetSection::Piano,
                _ => PresetSection::Organ,
            };
            let block = u16::from(req.bank_lsb);
            let index = block * PC_PER_LSB + u16::from(req.program);
            (index < section.capacity()).then_some(PcTarget::Preset(section, index))
        }
        _ => None,
    }
}

/// Bank Select MSB / LSB and Program Change number that name flat location `index`.
pub fn pc_for_index(index: u16) -> (u8, u8, u8) {
    let index = index % TOTAL;
    (0, (index / PC_PER_LSB) as u8, (index % PC_PER_LSB) as u8)
}

impl ProgramUi {
    /// A Program Change arrived on the Global channel.
    pub fn apply_program_change(&mut self, req: ProgramRequest) -> Vec<AudioCommand> {
        match pc_target(req, self.loc) {
            Some(PcTarget::Program(loc)) => {
                self.screen = super::model::Screen::Home;
                let mut cmds = self.leave_live();
                cmds.extend(self.select_loc(loc));
                self.quiet_pc = Some(loc.index());
                cmds
            }
            Some(PcTarget::Live(slot)) => {
                self.live_armed = true;
                let mut cmds = self.live_select(slot + 1);
                // Selected by a Program Change: not sent back (manual p.57).
                cmds.retain(|c| !matches!(c, AudioCommand::SendProgramChange { .. }));
                cmds
            }
            Some(PcTarget::Preset(section, index)) => {
                self.request_preset_by_pc(section, index);
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    /// Queues the preset at `index` of `section`, when the opt-in is on and the location holds
    /// one.
    fn request_preset_by_pc(&mut self, section: PresetSection, index: u16) {
        if !self.preset_pc {
            return;
        }
        let Some(entry) = self.library.presets.entry_at(section, index) else {
            return;
        };
        let entry = entry.to_string();
        self.midi_preset = Some((section, entry.clone()));
        self.requests.push(LoadRequest::Preset {
            section,
            entry,
            single: None,
        });
    }

    /// Bank Select and Program Change naming the preset `entry`, for a preset picked here (opt-in).
    pub fn preset_announcement(&self, section: PresetSection, entry: &str) -> Option<AudioCommand> {
        if !self.preset_pc {
            return None;
        }
        let index = (0..section.capacity())
            .find(|&i| self.library.presets.entry_at(section, i) == Some(entry))?;
        Some(AudioCommand::SendProgramChange {
            bank_msb: preset_msb(section),
            bank_lsb: (index / PC_PER_LSB) as u8,
            program: (index % PC_PER_LSB) as u8,
        })
    }

    /// Program Up (`+`) / Down (`-`) presses from a pedal or foot switch: steps the location. The
    /// step wraps over the 512 locations, last to first (`ASSUMED`: the manual does not say what
    /// Program Up does on the last program; `ProgLoc::step` wraps for the PROGRAM dial too).
    pub fn step_program(&mut self, delta: i32) -> Vec<AudioCommand> {
        if delta == 0 {
            return Vec::new();
        }
        let loc = self.loc.step(delta);
        self.screen = super::model::Screen::Home;
        let mut cmds = self.leave_live();
        cmds.extend(self.select_loc(loc));
        cmds
    }
}

/// Locations per bank, re-exported for the tests of the mapping.
const _: () = assert!(PER_BANK * 2 == PC_PER_LSB);

#[cfg(test)]
mod tests {
    use super::*;

    fn req(msb: u8, lsb: u8, program: u8, bank_selected: bool) -> ProgramRequest {
        ProgramRequest {
            bank_msb: msb,
            bank_lsb: lsb,
            program,
            bank_selected,
        }
    }

    #[test]
    fn program_bank_uses_lsb_blocks_of_128() {
        let cur = ProgLoc::default();
        let t = pc_target(req(0, 2, 5, true), cur);
        assert_eq!(t, Some(PcTarget::Program(ProgLoc::from_index(2 * 128 + 5))));
        assert_eq!(
            pc_target(req(0, 9, 0, true), cur),
            Some(PcTarget::Program(ProgLoc::from_index(3 * 128))),
            "LSB above 3 clamps to the last Program bank"
        );
    }

    #[test]
    fn a_program_change_without_bank_select_stays_in_the_current_bank() {
        let cur = ProgLoc::from_index(300); // block 2
        assert_eq!(
            pc_target(req(0, 0, 7, false), cur),
            Some(PcTarget::Program(ProgLoc::from_index(2 * 128 + 7)))
        );
    }

    #[test]
    fn live_bank_and_unsupported_banks() {
        let cur = ProgLoc::default();
        assert_eq!(pc_target(req(1, 0, 3, true), cur), Some(PcTarget::Live(3)));
        assert_eq!(
            pc_target(req(1, 0, 8, true), cur),
            None,
            "only 8 Live slots"
        );
        assert_eq!(pc_target(req(5, 0, 1, true), cur), None);
    }

    #[test]
    fn preset_banks_name_a_section_location() {
        let cur = ProgLoc::default();
        for (msb, lsb, section, index) in [
            (2, 3, PresetSection::Synth, 3 * 128 + 1),
            (3, 0, PresetSection::Piano, 1),
            (4, 0, PresetSection::Organ, 1),
        ] {
            let t = pc_target(req(msb, lsb, 1, true), cur);
            assert_eq!(t, Some(PcTarget::Preset(section, index)));
            assert_eq!(preset_msb(section), msb);
        }
        assert_eq!(pc_target(req(4, 1, 0, true), cur), None, "Organ has 128");
    }

    #[test]
    fn a_preset_program_change_is_opt_in_and_queues_the_occupied_location() {
        let mut u = ProgramUi::default();
        let entry = "Organ Preset/Bank 1/B3.ns4o".to_string();
        let slots = [(2u16, entry.clone())];
        u.library.presets.set_factory(PresetSection::Organ, &slots);
        u.apply_program_change(req(4, 0, 2, true));
        assert!(u.requests.is_empty(), "off by default");
        assert!(u
            .preset_announcement(PresetSection::Organ, &entry)
            .is_none());

        u.preset_pc = true;
        u.apply_program_change(req(4, 0, 3, true));
        assert!(u.requests.is_empty(), "empty location");
        u.apply_program_change(req(4, 0, 2, true));
        assert_eq!(u.midi_preset, Some((PresetSection::Organ, entry.clone())));
        assert_eq!(u.requests.len(), 1);
        assert!(matches!(
            u.preset_announcement(PresetSection::Organ, &entry),
            Some(AudioCommand::SendProgramChange {
                bank_msb: 4,
                bank_lsb: 0,
                program: 2
            })
        ));
    }

    #[test]
    fn pc_for_index_inverts_the_mapping() {
        for index in [0u16, 127, 128, 300, TOTAL - 1] {
            let (msb, lsb, program) = pc_for_index(index);
            let t = pc_target(req(msb, lsb, program, true), ProgLoc::default());
            assert_eq!(t, Some(PcTarget::Program(ProgLoc::from_index(index))));
        }
    }

    #[test]
    fn received_program_change_selects_and_marks_the_echo_guard() {
        let mut u = ProgramUi::default();
        let cmds = u.apply_program_change(req(0, 1, 10, true));
        assert!(cmds.is_empty(), "no archive open: the request is queued");
        assert_eq!(u.loc, ProgLoc::from_index(128 + 10));
        assert_eq!(u.quiet_pc, Some(128 + 10));
        u.apply_program_change(req(0, 0, 0, false));
        assert_eq!(u.loc, ProgLoc::from_index(128), "same bank, no Bank Select");
        // A manual selection after a mark whose load never came drops the stale mark.
        u.select_loc(ProgLoc::from_index(5));
        assert_eq!(u.quiet_pc, None);
    }

    #[test]
    fn pedal_steps_move_the_location_and_wrap() {
        let mut u = ProgramUi::default();
        u.step_program(1);
        assert_eq!(u.loc.index(), 1);
        u.step_program(-2);
        assert_eq!(u.loc.index(), TOTAL - 1);
        let before = u.loc;
        assert!(u.step_program(0).is_empty());
        assert_eq!(u.loc, before);
    }

    #[test]
    fn live_program_change_recalls_the_slot() {
        let mut u = ProgramUi::default();
        u.apply_program_change(req(1, 0, 2, true));
        assert_eq!(u.title, "Live 3");
    }
}
