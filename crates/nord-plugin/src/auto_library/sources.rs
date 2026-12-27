//! Sounds outside the project's library file: the banks the user merged into the editor's
//! catalog, and single files opened on their own. Stored and resolved as [`BankRef`] strings.

use super::archive::{bank_key, current_stamp, index, read_entry, wanted_sounds, Indexed, Wanted};
use super::restored::Banks;
use nord_core::cbin::{Ns4BackupArchive, ProgramDecoded, SectionPreset};
use nord_core::piano::NpnoSound;
use nord_gui::library::{decode_piano_file, BankRef};
use nord_gui::modern_ui::persist;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One sound's bytes, and its key among the decoded sounds of this process.
pub(super) struct Source {
    pub key: String,
    file: PathBuf,
    /// The entry in `file` and its index; `None` when the file is the sound.
    entry: Option<(Arc<Indexed>, String)>,
}

impl Source {
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        match &self.entry {
            Some((lib, entry)) => read_entry(&self.file, &lib.archive, entry),
            None => std::fs::read(&self.file).map_err(|e| e.to_string()),
        }
    }

    pub fn piano(&self) -> Result<NpnoSound, String> {
        match &self.entry {
            Some(_) => self.bytes().and_then(|b| NpnoSound::from_npno_bytes(&b)),
            // A dropped `.sfz` reads the sample files beside it.
            None => decode_piano_file(&self.file),
        }
    }
}

#[derive(Default)]
pub(super) struct MergedBanks {
    pub paths: Vec<PathBuf>,
    read: HashMap<PathBuf, Arc<Indexed>>,
}

impl MergedBanks {
    /// The merged banks of the user's editor settings; none under test, which never reads them.
    pub fn saved() -> Self {
        let prefs = (!cfg!(test))
            .then(persist::default_prefs_path)
            .flatten()
            .and_then(|p| persist::load_from(&p));
        let paths = prefs
            .filter(|p| p.auto_load_banks)
            .map(|p| {
                let trimmed = |s: &String| PathBuf::from(s.trim().trim_matches('"'));
                p.extra_library_paths.iter().map(trimmed).collect()
            })
            .unwrap_or_default();
        Self {
            paths,
            ..Default::default()
        }
    }

    /// The index of the bank at `path`, read again when the file changed.
    fn open(&mut self, path: &Path) -> Result<Arc<Indexed>, String> {
        let stamp = current_stamp(path);
        if let Some(lib) = self.read.get(path).filter(|l| l.stamp == stamp) {
            return Ok(Arc::clone(lib));
        }
        let lib = Arc::new(index(path)?);
        self.read.insert(path.to_path_buf(), Arc::clone(&lib));
        Ok(lib)
    }

    /// Every merged bank that opens, in the order they were merged.
    fn banks(&mut self) -> Vec<(PathBuf, Arc<Indexed>)> {
        let paths = self.paths.clone();
        paths
            .into_iter()
            .filter_map(|p| self.open(&p).ok().map(|lib| (p, lib)))
            .collect()
    }

    /// Fills what the primary library lacks of `prog`'s sounds from the merged banks, as the
    /// editor's catalog does.
    pub fn fill_program(
        &mut self,
        prog: &ProgramDecoded,
        pianos: &mut [Wanted; 2],
        samples: &mut [Wanted; 3],
    ) {
        for (path, lib) in self.banks() {
            let (p, s) = wanted_sounds(&lib.archive, prog);
            let slots = pianos.iter_mut().chain(samples.iter_mut());
            for (slot, found) in slots.zip(p.into_iter().chain(s)) {
                if slot.is_none() {
                    *slot = found.map(|entry| BankRef::merged(&path, &entry));
                }
            }
        }
    }

    /// The sounds `preset` names: the primary library first, then the merged banks.
    pub fn resolve_preset(&mut self, primary: &Ns4BackupArchive, preset: &SectionPreset) -> Banks {
        let names = |archive: &Ns4BackupArchive| {
            let r = preset.resolve_sounds(archive);
            [r.piano_a, r.piano_b, r.synth_a, r.synth_b, r.synth_c]
        };
        let mut out = names(primary);
        for (path, lib) in self.banks() {
            for (slot, found) in out.iter_mut().zip(names(&lib.archive)) {
                if slot.is_none() {
                    *slot = found.map(|entry| BankRef::merged(&path, &entry));
                }
            }
        }
        out
    }

    /// Where the sound `stored` names is read from; `library` / `lib` is the primary one.
    pub fn source(
        &mut self,
        library: &Path,
        lib: &Arc<Indexed>,
        stored: &str,
    ) -> Result<Source, String> {
        let (file, entry) = match BankRef::parse(stored) {
            BankRef::File(file) => (file.to_path_buf(), None),
            BankRef::Merged { bank, entry } => {
                let other = self.open(bank)?;
                (bank.to_path_buf(), Some((other, entry.to_string())))
            }
            BankRef::Entry(entry) => {
                let primary = Arc::clone(lib);
                (library.to_path_buf(), Some((primary, entry.to_string())))
            }
        };
        let key = match &entry {
            Some((lib, entry)) => bank_key(&file, &lib.stamp, entry),
            None => bank_key(&file, &current_stamp(&file), ""),
        };
        Ok(Source { key, file, entry })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::{nord_name_hash, stored_archive};

    fn bank(name: &str, entry: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("nd-src-{name}-{}.ns4b", std::process::id()));
        std::fs::write(&path, stored_archive(&[(entry, &b"abc"[..])]).unwrap()).unwrap();
        path
    }

    /// Issue #1779: a program whose piano is in a merged bank.
    #[test]
    fn a_merged_bank_gives_what_the_primary_lacks() {
        let main = bank("main", "Piano/Grand/Other.npno");
        let extra = bank("extra", "Piano/Grand/Test Grand.npno");
        let primary = Arc::new(index(&main).unwrap());
        let mut merged = MergedBanks {
            paths: vec![PathBuf::from("missing.ns4b"), extra.clone()],
            ..Default::default()
        };
        let mut prog = ProgramDecoded::default();
        prog.piano.layer_a.enabled = true;
        prog.piano.layer_a.name_hash = nord_name_hash("Test Grand");
        let (mut pianos, mut samples) = wanted_sounds(&primary.archive, &prog);
        assert_eq!(pianos[0], None, "not in the primary library");
        merged.fill_program(&prog, &mut pianos, &mut samples);
        let want = BankRef::merged(&extra, "Piano/Grand/Test Grand.npno");
        assert_eq!(pianos[0], Some(want.clone()));
        let source = merged.source(&main, &primary, &want).unwrap();
        assert_eq!(source.bytes().unwrap(), b"abc");
        for f in [main, extra] {
            let _ = std::fs::remove_file(f);
        }
    }
}
