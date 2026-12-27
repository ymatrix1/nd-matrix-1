//! Builds the sound report off the UI thread: the folder scan reads every file and the program
//! comparison reads every program of the backup.

use nord_core::cbin::sound_report::{
    archive_duplicates, archive_match, folder_duplicates, sound_users, DuplicateGroup, NameMatch,
    SoundHashes,
};
use nord_core::cbin::{
    duplicate_sets, program_fingerprint, CbinFile, Ns4BackupArchive, SoundFolder, SoundKind,
};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One file of the sound folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundRow {
    pub kind: SoundKind,
    pub name: String,
    pub size: u64,
    /// `None` without an opened backup.
    pub status: Option<NameMatch>,
    /// Programs of the backup that use it.
    pub users: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundReport {
    pub folder: Option<PathBuf>,
    pub rows: Vec<SoundRow>,
    pub skipped: usize,
    pub folder_duplicates: Vec<DuplicateGroup>,
    pub has_backup: bool,
    pub backup_duplicates: Vec<DuplicateGroup>,
    /// Slots (`Bank A/Name`) holding the same program.
    pub program_duplicates: Vec<Vec<String>>,
    pub unread_programs: usize,
}

/// `(slot label, hashes, fingerprint)` of every readable program, and how many were not.
fn programs<R: Read + Seek>(
    archive: &Ns4BackupArchive,
    reader: &mut R,
) -> (Vec<(String, SoundHashes, u32)>, usize) {
    let mut out = Vec::new();
    let mut unread = 0;
    for (i, e) in archive.entries().iter().enumerate() {
        if !e.name.to_ascii_lowercase().ends_with(".ns4p") {
            continue;
        }
        let parsed = archive
            .read_entry_by_index(reader, i)
            .ok()
            .and_then(|bytes| Some((CbinFile::parse(&bytes).ok()?, bytes)));
        let Some((file, bytes)) = parsed else {
            unread += 1;
            continue;
        };
        let label = e.name.trim_start_matches("Program/");
        let label = label.rsplit_once('.').map_or(label, |(s, _)| s);
        out.push((
            label.to_owned(),
            SoundHashes::of_bytes(&bytes),
            program_fingerprint(&file),
        ));
    }
    (out, unread)
}

fn report<R: Read + Seek>(
    backup: Option<(&Ns4BackupArchive, &mut R)>,
    folder: Option<&Path>,
) -> Result<SoundReport, String> {
    let folder = folder
        .map(|p| SoundFolder::scan(p).map_err(|e| format!("{}: {e}", p.display())))
        .transpose()?;
    let mut out = SoundReport::default();
    let mut hashes = Vec::new();
    let mut archive = None;
    if let Some((a, reader)) = backup {
        let (found, unread) = programs(a, reader);
        out.has_backup = true;
        out.unread_programs = unread;
        out.backup_duplicates = archive_duplicates(a);
        out.program_duplicates = duplicate_sets(found.iter().map(|p| p.2))
            .into_iter()
            .map(|set| set.into_iter().map(|i| found[i].0.clone()).collect())
            .collect();
        hashes = found.into_iter().map(|p| p.1).collect();
        archive = Some(a);
    }
    if let Some(f) = folder {
        out.rows = f
            .sounds
            .iter()
            .zip(sound_users(&hashes, &f))
            .map(|(s, users)| SoundRow {
                kind: s.kind,
                name: s.relative.clone(),
                size: s.size,
                status: archive.map(|a| archive_match(a, s)),
                users,
            })
            .collect();
        out.skipped = f.skipped;
        out.folder_duplicates = folder_duplicates(&f);
        out.folder = Some(f.root);
    }
    Ok(out)
}

/// The report of the backup at `backup.1` (its index already read) and of `folder`.
pub(super) fn build(
    backup: Option<(Arc<Ns4BackupArchive>, PathBuf)>,
    folder: Option<PathBuf>,
) -> Result<SoundReport, String> {
    let mut opened = match &backup {
        Some((a, path)) => {
            let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Some((a.as_ref(), BufReader::new(file)))
        }
        None => None,
    };
    report(opened.as_mut().map(|(a, r)| (*a, r)), folder.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::{stored_archive, ProgramDecoded};
    use std::io::Cursor;

    #[test]
    fn a_backup_reports_repeated_programs_and_sounds() {
        // The fingerprint ignores bank, location and checksum.
        let program = |slot| {
            let p = ProgramDecoded::default();
            p.to_cbin_file(0, slot).expect("program").to_bytes()
        };
        let (one, two) = (program(0), program(1));
        let zip = stored_archive(&[
            ("Program/Bank A/One.ns4p", &one),
            ("Program/Bank A/Two.ns4p", &two),
            ("Program/Bank A/Bad.ns4p", b"junk"),
            ("Piano/a.npno", b"same"),
            ("Piano/b.npno", b"same"),
        ])
        .unwrap();
        let archive = Ns4BackupArchive::from_bytes(&zip).unwrap();
        let r = report(Some((&archive, &mut Cursor::new(&zip))), None).unwrap();
        assert!(r.has_backup && r.folder.is_none());
        assert_eq!(r.backup_duplicates.len(), 1);
        assert_eq!(r.unread_programs, 1);
        assert_eq!(r.program_duplicates, [["Bank A/One", "Bank A/Two"]]);
    }
}
