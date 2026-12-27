//! What the sound views of the library manager and the Modern UI read from a backup: its sounds,
//! the memory they take, repeated sounds, and how a folder file relates to it
//! (`docs/specs/library-manager.md` section 7). Read-only.

use super::{
    sound_duplicates::{sound_duplicates, DuplicateReason, SoundIdentity},
    CbinFile, MemoryMeter, Ns4BackupArchive, Ns4BackupEntry, ProgramDecoded, SoundFile,
    SoundFolder, SoundKind, SoundMemory,
};
use std::path::Path;

/// File name of an archive entry without its folders and extension.
pub fn entry_stem(entry: &str) -> &str {
    Path::new(entry)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(entry)
}

/// The `.npno` / `.nsmp4` entries of a backup.
pub fn archive_sounds(
    archive: &Ns4BackupArchive,
) -> impl Iterator<Item = (SoundKind, &Ns4BackupEntry)> {
    archive
        .entries()
        .iter()
        .filter_map(|e| SoundKind::of_name(&e.name).map(|k| (k, e)))
}

/// Memory the sounds of a backup take, by file size.
pub fn archive_memory(archive: &Ns4BackupArchive) -> SoundMemory {
    let mut out = SoundMemory::default();
    for (kind, e) in archive_sounds(archive) {
        out.meter_mut(kind).used += e.uncompressed_size;
    }
    out
}

/// A size in binary megabytes, the unit of the memory meters.
pub fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / f64::from(1 << 20))
}

/// Text inside a meter: used of capacity, what a save adds and what is left or missing.
pub fn meter_text(m: &MemoryMeter) -> String {
    let name = match m.kind {
        SoundKind::Piano => "Piano",
        SoundKind::Sample => "Sample",
    };
    let gb = |b: u64| b as f64 / f64::from(1 << 30);
    let mut text = format!("{name} {:.2} of {:.0} GB", gb(m.total()), gb(m.capacity()));
    if m.added > 0 {
        text.push_str(&format!(" · +{}", megabytes(m.added)));
    }
    if m.over() > 0 {
        text.push_str(&format!(" · {} over", megabytes(m.over())));
    } else {
        text.push_str(&format!(" · {} free", megabytes(m.free())));
    }
    text
}

/// Name hashes of the pianos (`.npno`) and samples (`.nsmp4`) a program uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundHashes {
    pub pianos: Vec<u32>,
    pub samples: Vec<u32>,
}

impl SoundHashes {
    /// Piano layers A/B with a model hash, Synth layers A/B/C in Sample mode.
    pub fn of(prog: &ProgramDecoded) -> Self {
        let mut pianos: Vec<u32> = [prog.piano.layer_a.name_hash, prog.piano.layer_b.name_hash]
            .into_iter()
            .filter(|&h| h != 0)
            .collect();
        pianos.dedup();
        let mut samples = Vec::new();
        for l in [
            &prog.synth.layer_a,
            &prog.synth.layer_b,
            &prog.synth.layer_c,
        ] {
            if l.osc_mode == crate::synth::SynthOscMode::Sample
                && l.sample_id != 0
                && !samples.contains(&l.sample_id)
            {
                samples.push(l.sample_id);
            }
        }
        Self { pianos, samples }
    }

    /// Hashes of a raw `.ns4p` (empty when it does not decode).
    pub fn of_bytes(bytes: &[u8]) -> Self {
        CbinFile::parse(bytes)
            .and_then(|f| ProgramDecoded::from_cbin_file(&f))
            .map(|p| Self::of(&p))
            .unwrap_or_default()
    }
}

impl SoundHashes {
    /// Every `(memory, hash)` the program needs.
    pub fn iter(&self) -> impl Iterator<Item = (SoundKind, u32)> + '_ {
        let pianos = self.pianos.iter().map(|&x| (SoundKind::Piano, x));
        pianos.chain(self.samples.iter().map(|&x| (SoundKind::Sample, x)))
    }
}

/// How many of `programs` use each folder file, in folder order.
pub fn sound_users(programs: &[SoundHashes], folder: &SoundFolder) -> Vec<usize> {
    folder
        .sounds
        .iter()
        .map(|f| {
            programs
                .iter()
                .filter(|h| h.iter().any(|(k, x)| k == f.kind && f.matches_hash(x)))
                .count()
        })
        .collect()
}

/// One duplicate group as text: a headline and the files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub title: String,
    pub members: Vec<String>,
}

fn groups(names: &[String], items: &[SoundIdentity]) -> Vec<DuplicateGroup> {
    sound_duplicates(items)
        .into_iter()
        .map(|d| DuplicateGroup {
            title: match d.reason {
                DuplicateReason::SameContent => format!(
                    "Same content: {} more than needed",
                    megabytes(d.extra_bytes)
                ),
                DuplicateReason::SameName => {
                    "Same name, different content: a program cannot tell them apart".into()
                }
            },
            members: d.members.iter().map(|&i| names[i].clone()).collect(),
        })
        .collect()
}

/// Repeated sounds of a backup.
pub fn archive_duplicates(archive: &Ns4BackupArchive) -> Vec<DuplicateGroup> {
    let (names, items): (Vec<_>, Vec<_>) = archive_sounds(archive)
        .map(|(kind, e)| {
            let item = SoundIdentity {
                kind,
                stem: entry_stem(&e.name),
                size: e.uncompressed_size,
                crc32: e.crc32,
            };
            (e.name.clone(), item)
        })
        .unzip();
    groups(&names, &items)
}

/// Repeated sounds of a sound folder.
pub fn folder_duplicates(folder: &SoundFolder) -> Vec<DuplicateGroup> {
    let (names, items): (Vec<_>, Vec<_>) = folder
        .sounds
        .iter()
        .map(|f| {
            let item = SoundIdentity {
                kind: f.kind,
                stem: f.stem(),
                size: f.size,
                crc32: f.crc32,
            };
            (f.relative.clone(), item)
        })
        .unzip();
    groups(&names, &items)
}

/// What a backup holds under the name of a folder file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameMatch {
    /// An entry of this name has these bytes.
    Same,
    /// The name is there with other bytes.
    OtherContent,
    /// No entry of this kind has the name (any case).
    Absent,
}

pub fn archive_match(archive: &Ns4BackupArchive, file: &SoundFile) -> NameMatch {
    let mut named = archive_sounds(archive)
        .filter(|(k, e)| *k == file.kind && entry_stem(&e.name).eq_ignore_ascii_case(file.stem()))
        .peekable();
    if named.peek().is_none() {
        NameMatch::Absent
    } else if named.any(|(_, e)| (e.uncompressed_size, e.crc32) == (file.size, file.crc32)) {
        NameMatch::Same
    } else {
        NameMatch::OtherContent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::stored_archive;

    fn backup() -> Ns4BackupArchive {
        let bytes = stored_archive(&[
            ("Piano/Grand/Grand.npno", b"same bytes".as_slice()),
            ("Piano/Imported/Grand copy.npno", b"same bytes"),
            ("Samp Lib/Flute.nsmp4", b"flute"),
            ("Program/Bank A/One.ns4p", b"not a sound"),
        ])
        .unwrap();
        Ns4BackupArchive::from_bytes(&bytes).unwrap()
    }

    #[test]
    fn memory_counts_sounds_by_kind() {
        let m = archive_memory(&backup());
        assert_eq!((m.piano.used, m.sample.used), (20, 5));
        assert_eq!(archive_sounds(&backup()).count(), 3);
    }

    #[test]
    fn repeated_content_is_grouped() {
        let g = archive_duplicates(&backup());
        assert_eq!(g.len(), 1);
        assert!(g[0].title.starts_with("Same content"));
        assert_eq!(
            g[0].members,
            ["Piano/Grand/Grand.npno", "Piano/Imported/Grand copy.npno"]
        );
    }

    #[test]
    fn a_folder_file_is_matched_by_name_then_bytes() {
        let root = std::env::temp_dir().join(format!("ns4-sound-report-{}", std::process::id()));
        std::fs::create_dir_all(root.join("x")).unwrap();
        let file = |body: &[u8]| [b"CBIN\x01\0\0\0npno".as_slice(), body].concat();
        std::fs::write(root.join("Grand.npno"), file(b"a")).unwrap();
        std::fs::write(root.join("x/GRAND.npno"), file(b"bb")).unwrap();
        std::fs::write(root.join("New.npno"), file(b"c")).unwrap();
        let folder = SoundFolder::scan(&root).unwrap();
        let held = stored_archive(&[("Piano/Grand.npno", &file(b"a"))]).unwrap();
        let held = Ns4BackupArchive::from_bytes(&held).unwrap();
        let of = |name: &str| {
            let f = folder.sounds.iter().find(|f| f.relative == name).unwrap();
            archive_match(&held, f)
        };
        assert_eq!(of("Grand.npno"), NameMatch::Same);
        assert_eq!(of("x/GRAND.npno"), NameMatch::OtherContent);
        assert_eq!(of("New.npno"), NameMatch::Absent);
        assert!(folder_duplicates(&folder)[0].title.starts_with("Same name"));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn programs_are_counted_per_folder_file() {
        let root = std::env::temp_dir().join(format!("ns4-sound-users-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Grand.npno"), b"CBIN\x01\0\0\0npnox").unwrap();
        let folder = SoundFolder::scan(&root).unwrap();
        let hash = crate::cbin::presets::nord_name_hash("Grand");
        let uses = SoundHashes {
            pianos: vec![hash],
            samples: Vec::new(),
        };
        let other = SoundHashes {
            pianos: Vec::new(),
            samples: vec![hash],
        };
        assert_eq!(sound_users(&[uses.clone(), other, uses], &folder), [2]);
        assert_eq!(SoundHashes::of_bytes(b"junk"), SoundHashes::default());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_size_is_in_binary_megabytes() {
        assert_eq!(megabytes(3 << 19), "1.5 MB");
    }

    #[test]
    fn a_meter_says_what_is_free_or_over() {
        let mut m = MemoryMeter::new(SoundKind::Piano);
        m.used = 1 << 30;
        assert_eq!(meter_text(&m), "Piano 1.00 of 2 GB · 1024.0 MB free");
        let mut s = MemoryMeter::new(SoundKind::Sample);
        s.used = 1 << 30;
        s.added = 1 << 20;
        assert_eq!(
            meter_text(&s),
            "Sample 1.00 of 1 GB · +1.0 MB · 1.0 MB over"
        );
    }
}
