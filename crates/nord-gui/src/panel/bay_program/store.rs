//! Program locations, the in-memory user library and the STORE state machine (manual p.41-42).

use super::name::NameEditor;
use nord_core::engine::ProgramState;
use std::collections::BTreeMap;

/// Program banks.
///
/// VERIFIED: `Edt_Program_kPos` (`0x32`) and `Edt_Program_kImportFocus` (`0x49`) in
/// `docs/research/arm-edit-params.csv` both span `0..=511` (512 total locations, `err = 0`); with
/// 8 pages of 8 programs per bank (64, manual p.41), that yields `512 / 64 = 8` banks (`A`..`H`).
/// Factory `.ns4b` RevK v1.66 populates 6 banks (`Bank A`..`Bank F`, 64 programs each = 384
/// `.ns4p`). Checked by `tools/verify_gui_panel_provenance.py`.
pub const BANKS: u8 = 8;
/// Pages per bank and programs per page (manual p.41).
pub const PAGES: u8 = 8;
/// Programs per bank.
pub const PER_BANK: u16 = 64;
/// Total program locations.
pub const TOTAL: u16 = BANKS as u16 * PER_BANK;

/// A program location such as `C:87` (bank C, page 8, program 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ProgLoc {
    pub bank: u8,
    /// Page `0..8` (shown as 1..8).
    pub page: u8,
    /// Program button `0..8` (shown as 1..8).
    pub slot: u8,
}

impl ProgLoc {
    /// Label as the display shows it: `A:11`.
    pub fn label(self) -> String {
        format!(
            "{}:{}{}",
            (b'A' + self.bank.min(BANKS - 1)) as char,
            self.page + 1,
            self.slot + 1
        )
    }

    /// Flat index `0..TOTAL`.
    pub fn index(self) -> u16 {
        u16::from(self.bank) * PER_BANK + u16::from(self.page) * 8 + u16::from(self.slot)
    }

    /// Location of flat index `i` (wraps).
    pub fn from_index(i: u16) -> Self {
        let i = i % TOTAL;
        Self {
            bank: (i / PER_BANK) as u8,
            page: ((i % PER_BANK) / 8) as u8,
            slot: (i % 8) as u8,
        }
    }

    /// Parses `A:11`; `None` when malformed or out of range.
    pub fn parse(s: &str) -> Option<Self> {
        let b = s.as_bytes();
        if b.len() != 4 || b[1] != b':' {
            return None;
        }
        let bank = b[0].checked_sub(b'A')?;
        let page = b[2].checked_sub(b'1')?;
        let slot = b[3].checked_sub(b'1')?;
        (bank < BANKS && page < PAGES && slot < 8).then_some(Self { bank, page, slot })
    }

    /// Move by `delta` programs (wraps over all banks).
    pub fn step(self, delta: i32) -> Self {
        let i = (i32::from(self.index()) + delta).rem_euclid(i32::from(TOTAL));
        Self::from_index(i as u16)
    }
}

/// A program stored by the user into the in-memory library.
#[derive(Debug, Clone)]
pub struct UserProgram {
    pub name: String,
    /// Index into `name::CATEGORIES`.
    pub category: usize,
    pub state: Box<ProgramState>,
}

/// In-memory program storage: banks plus the eight Live slots. Nothing is written to disk.
#[derive(Debug, Clone, Default)]
pub struct UserLibrary {
    pub(super) programs: BTreeMap<u16, UserProgram>,
    live: [Option<Box<ProgramState>>; 8],
    /// Archive entry that sits at each location of the opened `.ns4b` (flat index -> entry path),
    /// read from the entry headers; Organize moves these along with the user programs.
    pub(super) factory: BTreeMap<u16, String>,
    /// Preset Library entries of the opened backup, rearranged by Preset Organize.
    pub presets: super::organize_presets::PresetLibrary,
}

impl UserLibrary {
    /// Stored program at `loc`.
    pub fn get(&self, loc: ProgLoc) -> Option<&UserProgram> {
        self.programs.get(&loc.index())
    }

    /// Store (overwrite) a program.
    pub fn put(&mut self, loc: ProgLoc, p: UserProgram) {
        self.programs.insert(loc.index(), p);
    }

    /// Live slot `0..8`.
    pub fn live(&self, slot: u8) -> Option<&ProgramState> {
        self.live.get(usize::from(slot))?.as_deref()
    }

    /// Store into Live slot `0..8` (ignored when out of range).
    pub fn put_live(&mut self, slot: u8, state: Box<ProgramState>) {
        if let Some(s) = self.live.get_mut(usize::from(slot)) {
            *s = Some(state);
        }
    }
}

/// What a snapshot reply from the DSP thread is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingSnapshot {
    /// STORE into a bank location.
    Bank {
        loc: ProgLoc,
        name: String,
        category: usize,
    },
    /// Live Mode auto-store into slot `0..8`.
    Live(u8),
    /// STORE of a section preset into the Preset Library (flat location `loc`).
    Preset {
        kind: super::model::PresetKind,
        loc: u16,
        name: String,
    },
}

/// Where a STORE writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreTarget {
    /// A program bank location.
    Bank(ProgLoc),
    /// A Live program location (LIVE MODE pressed during Store).
    Live(u8),
}

/// STORE progress: Idle, naming (STORE AS), choosing a location.
#[derive(Debug, Clone, Default)]
pub struct StoreFlow {
    pub stage: StoreStage,
    pub target: Option<StoreTarget>,
    pub editor: NameEditor,
    /// "Store Preset To": a PRESET LIBRARY button was pressed during Choosing; the section and
    /// the flat location of the Preset Library (`preset_store.rs`).
    pub preset: Option<(super::model::PresetKind, u16)>,
}

/// Stage of a Store operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreStage {
    #[default]
    Idle,
    /// STORE PROGRAM AS: editing the name.
    Naming,
    /// STORE PROGRAM TO: choosing the location; STORE confirms.
    Choosing,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_labels_round_trip() {
        let l = ProgLoc::parse("C:87").unwrap();
        assert_eq!((l.bank, l.page, l.slot), (2, 7, 6));
        assert_eq!(l.label(), "C:87");
        assert_eq!(ProgLoc::from_index(l.index()), l);
        assert_eq!(ProgLoc::parse("A:11").unwrap().index(), 0);
        assert_eq!(ProgLoc::parse("Z:11"), None);
        assert_eq!(ProgLoc::parse("A:91"), None);
        assert_eq!(ProgLoc::parse("A:1"), None);
    }
}
