//! Offline sound library manager ("ND Manager").
//!
//! Opens Nord Stage 4 backups (`.ns4b`) and Sound Manager bundles (`.ns4pbundle`) without the
//! instrument, places programs from any open library into the banks of a base backup (copying
//! the pianos and samples they use when the base lacks them), moves, renames and clears
//! programs, saves the result as a new `.ns4b`, and exports chosen programs as a `.ns4pbundle`.
//! It also lists a folder of sounds, shows the piano and sample memory the backup takes, and
//! reports duplicate sounds and programs.
//! The window (`ui`, feature `app`) is a thin layer over these modules; every operation is
//! tested here.

pub mod bundle;
pub mod error;
pub mod library;
pub mod plan;
pub mod save;
pub mod sounds;
#[cfg(feature = "app")]
pub mod ui;

/// Banks of a Nord Stage 4 program library (`A..H`).
/// VERIFIED: `bank_index` `0..7` in the `.ns4p` header; the Factory Restore fills A-F, G-H empty
/// (`docs/specs/cbin-and-presets.md` section 2), checked by
/// `tests::the_factory_restore_fills_banks_a_to_f_with_64_programs_each`.
pub const BANKS: u16 = 8;

/// Programs per bank. VERIFIED: `location_index` `0..63` (same source and test as [`BANKS`]:
/// `tests::the_factory_restore_fills_banks_a_to_f_with_64_programs_each`).
pub const PER_BANK: u16 = 64;

/// Bank letter shown to the user (`0` -> `A`).
pub fn bank_letter(bank: u16) -> char {
    (b'A' + bank.min(BANKS - 1) as u8) as char
}

/// `"A:11"` style label of a slot, as on the instrument (page and position 1-based, 8 per page).
pub fn slot_label(bank: u16, loc: u16) -> String {
    format!("{}:{}{}", bank_letter(bank), loc / 8 + 1, loc % 8 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_labels_follow_the_panel_bank_page_and_position() {
        assert_eq!(slot_label(0, 0), "A:11");
        assert_eq!(slot_label(0, 7), "A:18");
        assert_eq!(slot_label(0, 8), "A:21");
        assert_eq!(slot_label(7, 63), "H:88");
        assert_eq!(bank_letter(9), 'H');
    }

    /// Needs the factory bank (`.reference/` or `NS4_FACTORY_BACKUP`, local only, D20); returns
    /// early without it.
    #[test]
    fn the_factory_restore_fills_banks_a_to_f_with_64_programs_each() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
            || {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            },
            std::path::PathBuf::from,
        );
        let Ok(mut file) = std::fs::File::open(&path) else {
            nord_testskip::skip("factory backup not found");
            return;
        };
        let archive = nord_core::cbin::Ns4BackupArchive::parse(&mut file).expect("archive");
        let idx = nord_core::cbin::SlotIndex::read(&archive, &mut file).expect("index");
        let mut got: Vec<(u16, u16)> = idx.programs.iter().map(|p| (p.0, p.1)).collect();
        got.sort_unstable();
        let want: Vec<(u16, u16)> = (0..6)
            .flat_map(|b| (0..PER_BANK).map(move |l| (b, l)))
            .collect();
        assert_eq!(got, want);
        const { assert!(BANKS == 8) };
        eprintln!("{} factory programs checked", got.len());
    }

    /// The program headers of the factory backup use `location_index` up to `PER_BANK - 1`
    /// (`NS4_FACTORY_BACKUP` or `.reference/`; returns without the file).
    #[test]
    fn factory_locations_fill_a_bank_exactly() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
            || {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            },
            std::path::PathBuf::from,
        );
        if !path.is_file() {
            nord_testskip::skip("factory backup not found");
            return;
        }
        let archive = nord_core::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        let locations: std::collections::BTreeSet<u16> = archive
            .entries_with_ext(".ns4p")
            .iter()
            .map(|e| {
                let bytes = archive.read_entry(&mut file, &e.name).unwrap();
                nord_core::cbin::CbinFile::parse(&bytes)
                    .unwrap()
                    .header
                    .location_index
            })
            .collect();
        assert_eq!(locations, (0..PER_BANK).collect());
    }
}
