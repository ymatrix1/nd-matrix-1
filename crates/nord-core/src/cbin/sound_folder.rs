//! A folder on disk holding pianos (`.npno`) and samples (`.nsmp4`), listed for the library
//! manager (`docs/specs/library-manager.md`). Files are only read, never changed.

use super::crc32::crc32_extend;
use super::presets::nord_name_hash;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Which sound memory of the instrument a file goes into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoundKind {
    Piano,
    Sample,
}

impl SoundKind {
    /// Kind of a file or archive entry name (`.npno` / `.nsmp4`, any case).
    pub fn of_name(name: &str) -> Option<Self> {
        let ext = name.rsplit_once('.')?.1;
        if ext.eq_ignore_ascii_case("npno") {
            Some(Self::Piano)
        } else if ext.eq_ignore_ascii_case("nsmp4") {
            Some(Self::Sample)
        } else {
            None
        }
    }

    /// `CBIN` tag at `0x08` of a file of this kind.
    /// VERIFIED: every `.npno` and `.nsmp4` entry of the v1.66 Factory Restore starts `CBIN`
    /// and has `npno` / `nsmp` at `0x08`, checked by `cargo test -p nord-manager
    /// the_factory_bank_fits_both_memories` (needs the local file).
    fn tag(self) -> &'static [u8; 4] {
        match self {
            Self::Piano => b"npno",
            Self::Sample => b"nsmp",
        }
    }
}

/// One sound file of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundFile {
    pub path: PathBuf,
    /// Path below the folder, with `/` separators.
    pub relative: String,
    pub kind: SoundKind,
    /// File size in bytes.
    pub size: u64,
    /// CRC-32 of the whole file, as a backup archive records it for the same bytes.
    pub crc32: u32,
    hash: u32,
    upper_hash: u32,
}

impl SoundFile {
    /// Reads `path` once for its size and CRC-32. `Ok(None)` when it is not a `CBIN` file of
    /// the kind its extension names.
    pub fn read(path: &Path, relative: &str) -> io::Result<Option<Self>> {
        let Some(kind) = SoundKind::of_name(relative) else {
            return Ok(None);
        };
        let mut file = File::open(path)?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut head = Vec::with_capacity(12);
        let (mut size, mut crc) = (0u64, 0u32);
        loop {
            let n = match file.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            let want = 12 - head.len();
            head.extend_from_slice(&buf[..n.min(want)]);
            size += n as u64;
            crc = crc32_extend(crc, &buf[..n]);
        }
        if head.len() < 12 || &head[..4] != b"CBIN" || &head[8..12] != kind.tag() {
            return Ok(None);
        }
        let mut out = Self {
            path: path.to_path_buf(),
            relative: relative.to_string(),
            kind,
            size,
            crc32: crc,
            hash: 0,
            upper_hash: 0,
        };
        out.hash = nord_name_hash(out.stem());
        out.upper_hash = nord_name_hash(&out.stem().to_ascii_uppercase());
        Ok(Some(out))
    }

    /// File name without folder and extension: the name the instrument hashes.
    pub fn stem(&self) -> &str {
        let file = self.relative.rsplit('/').next().unwrap_or(&self.relative);
        file.rsplit_once('.').map_or(file, |(s, _)| s)
    }

    /// `true` when a program's name hash `h` means this file.
    pub fn matches_hash(&self, h: u32) -> bool {
        h != 0 && (self.hash == h || self.upper_hash == h)
    }
}

/// The sound files below a folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundFolder {
    pub root: PathBuf,
    /// Sorted by relative path.
    pub sounds: Vec<SoundFile>,
    /// `.npno` / `.nsmp4` files or subfolders that could not be used.
    pub skipped: usize,
}

impl SoundFolder {
    /// Lists `root` and every subfolder. Links to folders are not followed, so a link cycle
    /// cannot hang the scan.
    pub fn scan(root: &Path) -> io::Result<Self> {
        let mut out = Self {
            root: root.to_path_buf(),
            ..Self::default()
        };
        let mut pending = vec![(root.to_path_buf(), String::new())];
        while let Some((dir, prefix)) = pending.pop() {
            let entries = match std::fs::read_dir(&dir) {
                Ok(e) => e,
                Err(e) if prefix.is_empty() => return Err(e),
                Err(_) => {
                    out.skipped += 1;
                    continue;
                }
            };
            for entry in entries {
                let Ok(entry) = entry else {
                    out.skipped += 1;
                    continue;
                };
                let name = entry.file_name().to_string_lossy().into_owned();
                let relative = format!("{prefix}{name}");
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    pending.push((entry.path(), format!("{relative}/")));
                    continue;
                }
                // `._*` are the metadata files macOS writes beside real ones.
                if SoundKind::of_name(&name).is_none() || name.starts_with("._") {
                    continue;
                }
                let path = entry.path();
                if !path.is_file() {
                    out.skipped += 1;
                    continue;
                }
                match SoundFile::read(&path, &relative) {
                    Ok(Some(s)) => out.sounds.push(s),
                    _ => out.skipped += 1,
                }
            }
        }
        out.sounds.sort_by(|a, b| a.relative.cmp(&b.relative));
        Ok(out)
    }

    /// First file of `kind` that a program's name hash `h` means.
    pub fn find(&self, kind: SoundKind, h: u32) -> Option<&SoundFile> {
        self.sounds
            .iter()
            .find(|s| s.kind == kind && s.matches_hash(h))
    }
}

#[cfg(test)]
mod tests {
    use super::super::crc32::crc32;
    use super::*;

    fn cbin(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        [b"CBIN", &1u32.to_le_bytes()[..], tag, body].concat()
    }

    #[test]
    fn kinds_come_from_the_extension() {
        assert_eq!(SoundKind::of_name("a/B.NPNO"), Some(SoundKind::Piano));
        assert_eq!(SoundKind::of_name("x.nsmp4"), Some(SoundKind::Sample));
        assert_eq!(SoundKind::of_name("x.nsmp3"), None);
        assert_eq!(SoundKind::of_name("npno"), None);
    }

    #[test]
    fn a_scan_lists_sound_files_in_subfolders_and_skips_the_rest() {
        let root = std::env::temp_dir().join(format!("ns4-sound-folder-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Grand")).unwrap();
        // Longer than one read chunk, so size and CRC cover the streaming path.
        let grand = cbin(b"npno", &vec![7u8; 100_000]);
        std::fs::write(root.join("Grand/Grand X.npno"), &grand).unwrap();
        std::fs::write(root.join("Pad.nsmp4"), cbin(b"nsmp", b"pad")).unwrap();
        std::fs::write(root.join("Wrong.npno"), cbin(b"nsmp", b"x")).unwrap();
        std::fs::write(root.join("Short.nsmp4"), b"CBIN").unwrap();
        std::fs::write(root.join("._Pad.nsmp4"), b"mac").unwrap();
        std::fs::write(root.join("readme.txt"), b"hi").unwrap();

        let f = SoundFolder::scan(&root).unwrap();
        let listed: Vec<_> = f.sounds.iter().map(|s| s.relative.as_str()).collect();
        assert_eq!(listed, ["Grand/Grand X.npno", "Pad.nsmp4"]);
        assert_eq!(f.skipped, 2);
        let g = &f.sounds[0];
        assert_eq!(
            (g.stem(), g.size, g.crc32),
            ("Grand X", grand.len() as u64, crc32(&grand))
        );
        assert_eq!(f.find(SoundKind::Piano, nord_name_hash("Grand X")), Some(g));
        assert!(f
            .find(SoundKind::Piano, nord_name_hash("GRAND X"))
            .is_some());
        assert!(f
            .find(SoundKind::Sample, nord_name_hash("Grand X"))
            .is_none());
        assert!(f.find(SoundKind::Piano, 0).is_none());
        std::fs::remove_dir_all(&root).ok();
        assert!(SoundFolder::scan(&root).is_err());
    }

    /// Every `.npno` and `.nsmp4` entry of the factory backup starts `CBIN` with the tag of its
    /// kind (`NS4_FACTORY_BACKUP` or `.reference/`; returns without the file).
    #[test]
    fn the_factory_sounds_carry_the_tag_of_their_kind() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
            || {
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            },
            PathBuf::from,
        );
        if !path.is_file() {
            nord_testskip::skip("factory backup not found");
            return;
        }
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::io::BufReader::new(File::open(&path).unwrap());
        let mut checked = 0;
        for (i, e) in archive.entries().iter().enumerate() {
            let Some(kind) = SoundKind::of_name(&e.name) else {
                continue;
            };
            let head = archive
                .read_entry_prefix_by_index(&mut file, i, 12)
                .unwrap();
            assert_eq!(&head[..4], b"CBIN", "{}", e.name);
            assert_eq!(&head[8..12], kind.tag(), "{}", e.name);
            checked += 1;
        }
        assert!(checked > 200, "{checked}");
    }
}
