//! The program store of the live LLE engine, filled from the user's `.ns4b` backup.
//!
//! The store holds the whole bank of the wanted program: slot `k` of the store is location `k` of
//! that bank, so a host MIDI Program Change `k` selects the backup program at that location. The
//! wanted program itself is selected the same way once the engine has booted ([`recall`]). The
//! store cannot place a record at a chosen slot, so the firmware labels every bank as `A:..`, and
//! a location the backup does not fill holds a copy of the wanted program named [`MISSING_NAME`].
//!
//! The image is `nord_lle::program_store` over the template `DIR/arm/eeprom.bin`; it is built in
//! memory on the worker thread and never written. Spec: `docs/specs/lle-io.md`.

use std::path::PathBuf;

/// Which backup program the live engine boots with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreSource {
    pub library: PathBuf,
    /// Flat location, `bank * 64 + location`.
    pub location: u16,
}

impl StoreSource {
    /// From the library path the instance opens and its `library_program` value; `None` without
    /// a library or with the program Off (the engine then boots its template unchanged).
    pub fn new(library: Option<PathBuf>, program: i32) -> Option<Self> {
        Some(Self {
            library: library?,
            location: crate::library_select::location(program)?,
        })
    }
}

#[cfg(feature = "lle")]
pub use bank::{bank_store, recall, BankStore, MISSING_NAME};

#[cfg(feature = "lle")]
mod bank {
    use super::StoreSource;
    use crate::lle_bridge::live::BlockEngine;
    use nord_core::cbin::{Ns4BackupArchive, SlotIndex};
    use nord_core::lle_io::LleEvent;
    use nord_lle::keybed::TICK_HZ;
    use nord_lle::program_store;
    use std::path::Path;

    /// VERIFIED: a bank has 64 locations, the display labels `A:11`..`A:88`, checked by
    /// `library_select::tests::labels_follow_the_display_and_round_trip`.
    const PER_BANK: u16 = 64;
    const _: () = assert!(PER_BANK as usize <= program_store::MAX_PROGRAMS);

    /// Name of a slot whose location holds no usable program.
    pub const MISSING_NAME: &str = "Not in backup";

    /// ARM ticks between the boot and the Program Change, and after it.
    ///
    /// EMPIRICAL: the waits of `crates/nord-lle/tests/panel_display_fw.rs`
    /// (`several_stored_programs_are_found_in_record_order`, OS v1.66), where the selected name
    /// is on the screen after them; shorter waits were not tried.
    const SETTLE_TICKS: u64 = 6000;
    const RECALL_TICKS: u64 = 1500;

    /// A store image and the slot of the wanted program in it.
    pub struct BankStore {
        pub image: Vec<u8>,
        pub slot: u8,
    }

    /// `template` holding the bank of `source.location` from the backup, up to its last filled
    /// location. Fails when the wanted program itself can not be stored. Reads the file only.
    pub fn bank_store(template: &[u8], source: &StoreSource) -> Result<BankStore, String> {
        let path: &Path = &source.library;
        let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let archive = Ns4BackupArchive::open(path).map_err(|e| fail(&e))?;
        let slots = SlotIndex::read_file(path).map_err(|e| fail(&e))?;
        let (bank, slot) = (source.location / PER_BANK, source.location % PER_BANK);

        let read = |location: u16| -> Result<(String, Vec<u8>), String> {
            let entry = slots
                .program_at(bank, location)
                .ok_or_else(|| fail(&format!("no program at bank {bank} location {location}")))?;
            let bytes = archive
                .read_entry_from_file(path, entry)
                .map_err(|e| fail(&e))?;
            let stem = Path::new(entry).file_stem().unwrap_or_default();
            let name = stem.to_string_lossy().into_owned();
            // refuses what the store can not hold (another size, a bad checksum)
            program_store::with_program(template, &name, &bytes).map_err(|e| fail(&e))?;
            Ok((name, bytes))
        };
        let (_, wanted) = read(slot)?;
        let mut programs: Vec<(String, Vec<u8>)> = Vec::new();
        let mut kept = 0;
        for location in 0..PER_BANK {
            match read(location) {
                Ok(program) => {
                    programs.push(program);
                    kept = programs.len();
                }
                Err(e) => {
                    if slots.program_at(bank, location).is_some() {
                        nih_plug::nih_log!("LLE program store: {e}");
                    }
                    programs.push((MISSING_NAME.into(), wanted.clone()));
                }
            }
        }
        programs.truncate(kept);
        let records: Vec<(&str, &[u8])> = programs
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        Ok(BankStore {
            image: program_store::with_programs(template, &records)?,
            slot: slot as u8,
        })
    }

    /// Selects store slot `slot` on a freshly booted engine, rendering (and discarding) the time
    /// the firmware needs before and after. Slot 0 is where the boot already is.
    ///
    /// ASSUMED: MIDI channel 1 (byte 0) is the one the firmware listens on with the default
    /// settings; the run named above selected the slot on it. Other channels were not tried.
    pub fn recall(engine: &mut impl BlockEngine, rate: u32, slot: u8) -> Result<(), String> {
        if slot == 0 {
            return Ok(());
        }
        skip(engine, rate, SETTLE_TICKS)?;
        engine.handle_event(LleEvent::ProgramChange {
            channel: 0,
            program: slot,
        });
        skip(engine, rate, RECALL_TICKS)
    }

    /// Renders `ticks` ARM ticks worth of host frames.
    fn skip(engine: &mut impl BlockEngine, rate: u32, ticks: u64) -> Result<(), String> {
        let (mut left, mut right) = ([0.0f32; 64], [0.0f32; 64]);
        let mut frames = ticks * u64::from(rate) / TICK_HZ;
        while frames > 0 {
            let n = frames.min(left.len() as u64) as usize;
            let made = engine.render_block(&mut left[..n], &mut right[..n]);
            if let Some(e) = engine.fault() {
                return Err(e.to_string());
            }
            if made == 0 {
                return Err("the engine stopped producing frames".into());
            }
            frames = frames.saturating_sub(made as u64);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_source_needs_a_library_and_a_program() {
        let lib = Some(PathBuf::from("x.ns4b"));
        assert_eq!(StoreSource::new(None, 1), None);
        assert_eq!(StoreSource::new(lib.clone(), 0), None, "Off");
        assert_eq!(StoreSource::new(lib.clone(), 513), None);
        let s = StoreSource::new(lib, 66).unwrap();
        assert_eq!((s.library.as_path(), s.location), (Path::new("x.ns4b"), 65));
    }
}

#[cfg(all(test, feature = "lle"))]
mod bank_tests;
