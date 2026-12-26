//! Which pianos and samples a plan needs: the ones a save copies, the memory the result takes
//! and the programs that use a sound (`docs/specs/library-manager.md` section 7).

use crate::library::{stem, Library, SoundHashes};
use crate::plan::Plan;
use crate::save::{dest_path, IMPORTED_PIANO_DIR, IMPORTED_SAMPLE_DIR};
use nord_core::cbin::{Ns4BackupEntry, SoundFolder, SoundKind, SoundMemory};
use std::collections::HashSet;

/// Where a sound to be copied comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundSource {
    /// Entry `entry` of open library `lib`.
    Library { lib: usize, entry: String },
    /// Index into the sound folder's files.
    Folder(usize),
}

/// One sound a save copies into the backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundCopy {
    pub from: SoundSource,
    /// Path in the saved backup.
    pub name: String,
    pub kind: SoundKind,
    pub size: u64,
}

/// The sounds a save of a plan copies, and how many it cannot find.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundNeeds {
    pub copies: Vec<SoundCopy>,
    /// Sounds a placed program uses that neither an open library nor the folder holds.
    pub missing: usize,
}

/// The `.npno` / `.nsmp4` entries of a library.
pub fn library_sounds(lib: &Library) -> impl Iterator<Item = (SoundKind, &Ns4BackupEntry)> {
    lib.archive
        .entries()
        .iter()
        .filter_map(|e| SoundKind::of_name(&e.name).map(|k| (k, e)))
}

fn entry_of(lib: &Library, kind: SoundKind, hash: u32) -> Option<&str> {
    match kind {
        SoundKind::Piano => lib.piano_entry(hash),
        SoundKind::Sample => lib.sample_entry(hash),
    }
}

fn hashes_of(h: &SoundHashes) -> impl Iterator<Item = (SoundKind, u32)> + '_ {
    let pianos = h.pianos.iter().map(|&x| (SoundKind::Piano, x));
    pianos.chain(h.samples.iter().map(|&x| (SoundKind::Sample, x)))
}

/// The sounds the programs placed from other libraries need and the base lacks. The program's
/// own library is asked first, then the other open ones, then the sound folder.
pub fn needs(plan: &Plan, libs: &[Library], folder: Option<&SoundFolder>) -> SoundNeeds {
    let mut out = SoundNeeds::default();
    let Some(base) = libs.get(plan.base) else {
        return out;
    };
    let mut have: HashSet<String> = base
        .archive
        .entries()
        .iter()
        .map(|e| e.name.clone())
        .collect();
    for (_, slot) in plan.changes() {
        let Some(slot) = slot else { continue };
        if slot.lib == plan.base {
            continue;
        }
        let Some(program) = libs.get(slot.lib).and_then(|l| l.program(&slot.entry)) else {
            continue;
        };
        for (kind, hash) in hashes_of(&program.hashes) {
            if entry_of(base, kind, hash).is_some() {
                continue;
            }
            let others = (0..libs.len()).filter(|&i| i != slot.lib && i != plan.base);
            let in_library = std::iter::once(slot.lib)
                .chain(others)
                .find_map(|i| entry_of(&libs[i], kind, hash).map(|e| (i, e)));
            let fallback = match kind {
                SoundKind::Piano => IMPORTED_PIANO_DIR,
                SoundKind::Sample => IMPORTED_SAMPLE_DIR,
            };
            let copy = if let Some((lib, entry)) = in_library {
                SoundCopy {
                    from: SoundSource::Library {
                        lib,
                        entry: entry.to_string(),
                    },
                    name: dest_path(entry, fallback),
                    kind,
                    size: libs[lib].entry_size(entry),
                }
            } else if let Some((i, file)) = folder.and_then(|f| {
                let file = f.find(kind, hash)?;
                f.sounds.iter().position(|s| s == file).map(|i| (i, file))
            }) {
                SoundCopy {
                    from: SoundSource::Folder(i),
                    name: dest_path(&file.relative, fallback),
                    kind,
                    size: file.size,
                }
            } else {
                out.missing += 1;
                continue;
            };
            // Already copied for another program.
            if have.insert(copy.name.clone()) {
                out.copies.push(copy);
            }
        }
    }
    out
}

/// Memory the saved backup would take: every sound of the base (a save never removes one) plus
/// the copies.
pub fn memory(plan: &Plan, libs: &[Library], folder: Option<&SoundFolder>) -> SoundMemory {
    let mut out = SoundMemory::default();
    let Some(base) = libs.get(plan.base) else {
        return out;
    };
    for (kind, e) in library_sounds(base) {
        out.meter_mut(kind).used += e.uncompressed_size;
    }
    for c in needs(plan, libs, folder).copies {
        out.meter_mut(c.kind).added += c.size;
    }
    out
}

/// How a folder file relates to the base backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderStatus {
    /// The base holds this name with these bytes.
    InBase,
    /// The base holds this name with other bytes (the save keeps the base's).
    Differs,
    /// The next save copies this file.
    WillBeAdded,
    /// Not in the base and no placed program needs it.
    NotInBase,
}

/// Status of every folder file, in folder order.
pub fn folder_status(plan: &Plan, libs: &[Library], folder: &SoundFolder) -> Vec<FolderStatus> {
    let added: HashSet<usize> = needs(plan, libs, Some(folder))
        .copies
        .iter()
        .filter_map(|c| match c.from {
            SoundSource::Folder(i) => Some(i),
            SoundSource::Library { .. } => None,
        })
        .collect();
    let in_base: Vec<_> = libs
        .get(plan.base)
        .into_iter()
        .flat_map(library_sounds)
        .map(|(kind, e)| (kind, stem(&e.name), e))
        .collect();
    folder
        .sounds
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let mut same_name = in_base
                .iter()
                .filter(|(k, s, _)| *k == f.kind && s.eq_ignore_ascii_case(f.stem()))
                .peekable();
            if same_name.peek().is_some() {
                if same_name.any(|(_, _, e)| (e.uncompressed_size, e.crc32) == (f.size, f.crc32)) {
                    FolderStatus::InBase
                } else {
                    FolderStatus::Differs
                }
            } else if added.contains(&i) {
                FolderStatus::WillBeAdded
            } else {
                FolderStatus::NotInBase
            }
        })
        .collect()
}

/// How many programs of the plan's banks use each folder file, in folder order.
pub fn folder_users(plan: &Plan, libs: &[Library], folder: &SoundFolder) -> Vec<usize> {
    let used: Vec<SoundHashes> = plan
        .slots()
        .filter_map(|(_, s)| libs.get(s.lib)?.program(&s.entry))
        .map(|p| p.hashes.clone())
        .collect();
    folder
        .sounds
        .iter()
        .map(|f| {
            used.iter()
                .filter(|h| hashes_of(h).any(|(k, x)| k == f.kind && f.matches_hash(x)))
                .count()
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! A sound folder on disk, for this module and the save and window tests.
    use super::*;
    use std::path::PathBuf;

    /// Bytes of a minimal `.npno` / `.nsmp4` file.
    pub fn sound(tag: &str, body: &[u8]) -> Vec<u8> {
        [b"CBIN", &1u32.to_le_bytes()[..], tag.as_bytes(), body].concat()
    }

    /// Writes `files` into a new directory and scans it.
    pub fn folder(name: &str, files: &[(&str, &[u8])]) -> (PathBuf, SoundFolder) {
        let root = std::env::temp_dir().join(format!("ndm-{name}-{}", std::process::id()));
        for (path, data) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        }
        let scan = SoundFolder::scan(&root).unwrap();
        (root, scan)
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{folder, sound};
    use super::*;
    use crate::library::fixtures::{archive, base, bundle, program};

    /// A source whose program needs `Gone` piano and `Pad Z` sample but holds neither.
    fn bare() -> Library {
        let p = program(1, 0, Some("Gone"), Some("Pad Z"));
        Library::from_bytes("bare", archive(&[("Program/Bank B/Need.ns4p", &p)])).unwrap()
    }

    #[test]
    fn the_folder_supplies_only_what_no_library_holds() {
        let libs = vec![base(), bare(), bundle()];
        let gone = sound("npno", b"gone");
        let pad = sound("nsmp", b"folder pad");
        let (root, f) = folder("needs", &[("Gone.npno", &gone), ("Pad Z.nsmp4", &pad)]);
        let mut plan = Plan::new(0, &libs[0]);
        plan.place((1, 0), 1, "Program/Bank B/Need.ns4p", "Need");

        let without = needs(&plan, &libs, None);
        assert_eq!((without.copies.len(), without.missing), (1, 1));

        let with = needs(&plan, &libs, Some(&f));
        assert_eq!(with.missing, 0);
        let got: Vec<_> = with
            .copies
            .iter()
            .map(|c| (c.name.as_str(), c.size))
            .collect();
        // The bundle's copy of `Pad Z` wins over the folder's.
        assert_eq!(
            got,
            vec![
                ("Piano/Imported/Gone.npno", gone.len() as u64),
                ("Samp Lib/Samp Lib/Pad Z.nsmp4", 5)
            ]
        );

        let m = memory(&plan, &libs, Some(&f));
        assert_eq!((m.piano.used, m.piano.added), (7, gone.len() as u64));
        assert_eq!((m.sample.used, m.sample.added), (0, 5));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn folder_files_are_compared_with_the_base_and_counted_per_program() {
        let libs = vec![base(), bare()];
        let gone = sound("npno", b"gone");
        let other = sound("npno", b"not the base bytes");
        let spare = sound("nsmp", b"spare");
        let (root, f) = folder(
            "status",
            &[
                ("Gone.npno", &gone),
                ("Grand X.npno", &other),
                ("Spare.nsmp4", &spare),
            ],
        );
        let mut plan = Plan::new(0, &libs[0]);
        plan.place((1, 0), 1, "Program/Bank B/Need.ns4p", "Need");
        plan.place((1, 1), 1, "Program/Bank B/Need.ns4p", "Need 2");
        assert_eq!(
            folder_status(&plan, &libs, &f),
            vec![
                FolderStatus::WillBeAdded,
                FolderStatus::Differs,
                FolderStatus::NotInBase
            ]
        );
        // `Grand X` is used by `Warm` (A:11), `Gone` by both placed copies.
        assert_eq!(folder_users(&plan, &libs, &f), vec![2, 1, 0]);
        std::fs::remove_dir_all(root).ok();
    }

    /// The v1.66 Factory Restore must fit both memories (the evidence for their binary units,
    /// `nord_core::cbin::sound_memory`), and its sounds carry the `CBIN` tags the folder scan
    /// asks for. Returns early without the local file.
    #[test]
    fn the_factory_bank_fits_both_memories() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
            || {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            },
            std::path::PathBuf::from,
        );
        if !path.is_file() {
            return;
        }
        let libs = vec![Library::open(&path).unwrap()];
        let m = memory(&Plan::new(0, &libs[0]), &libs, None);
        assert_eq!(
            (m.piano.used, m.sample.used),
            (2_107_223_472, 1_035_508_992)
        );
        assert_eq!((m.piano.over(), m.sample.over()), (0, 0));

        let mut file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        for (i, e) in libs[0].archive.entries().iter().enumerate() {
            let tag: &[u8] = match SoundKind::of_name(&e.name) {
                Some(SoundKind::Piano) => b"npno",
                Some(SoundKind::Sample) => b"nsmp",
                None => continue,
            };
            let head = libs[0]
                .archive
                .read_entry_prefix_by_index(&mut file, i, 12)
                .unwrap();
            assert_eq!(
                (&head[..4], &head[8..12]),
                (&b"CBIN"[..], tag),
                "{}",
                e.name
            );
        }
    }
}
