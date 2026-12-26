//! Finds repeated sounds and programs (`docs/specs/library-manager.md` section 7). It only
//! reports; nothing is removed.

use super::container::CbinFile;
use super::crc32::crc32;
use super::sound_folder::SoundKind;
use std::collections::BTreeMap;

/// What identifies one sound: its kind, file stem, size and CRC-32.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundIdentity<'a> {
    pub kind: SoundKind,
    pub stem: &'a str,
    pub size: u64,
    pub crc32: u32,
}

/// Why two or more sounds are reported together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateReason {
    /// Same size and CRC-32 (under any names): the extra copies only take memory.
    SameContent,
    /// Same name (any case) but different content: a program cannot tell them apart.
    SameName,
}

/// A set of duplicate sounds, as indexes into the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateSounds {
    pub kind: SoundKind,
    pub reason: DuplicateReason,
    pub members: Vec<usize>,
    /// Bytes the copies after the first take (`0` for [`DuplicateReason::SameName`]).
    pub extra_bytes: u64,
}

/// Indexes of equal keys, for keys that occur more than once, in first-occurrence order.
pub fn duplicate_sets<K: Ord>(keys: impl IntoIterator<Item = K>) -> Vec<Vec<usize>> {
    let mut by_key: BTreeMap<K, Vec<usize>> = BTreeMap::new();
    for (i, k) in keys.into_iter().enumerate() {
        by_key.entry(k).or_default().push(i);
    }
    let mut sets: Vec<Vec<usize>> = by_key.into_values().filter(|v| v.len() > 1).collect();
    sets.sort_by_key(|v| v[0]);
    sets
}

/// Duplicate groups of `items`: identical content first, then clashing names.
pub fn sound_duplicates(items: &[SoundIdentity]) -> Vec<DuplicateSounds> {
    let mut out: Vec<DuplicateSounds> =
        duplicate_sets(items.iter().map(|s| (s.kind, s.size, s.crc32)))
            .into_iter()
            .map(|members| {
                let first = items[members[0]];
                DuplicateSounds {
                    kind: first.kind,
                    reason: DuplicateReason::SameContent,
                    extra_bytes: first.size * (members.len() as u64 - 1),
                    members,
                }
            })
            .collect();
    let names = items.iter().map(|s| (s.kind, s.stem.to_ascii_lowercase()));
    for members in duplicate_sets(names) {
        let first = items[members[0]];
        let differ = members
            .iter()
            .any(|&i| (items[i].size, items[i].crc32) != (first.size, first.crc32));
        if differ {
            out.push(DuplicateSounds {
                kind: first.kind,
                reason: DuplicateReason::SameName,
                members,
                extra_bytes: 0,
            });
        }
    }
    out
}

/// Value equal for two programs that differ only in their slot (and so their checksum).
/// Read-only: the file is not rewritten.
pub fn program_fingerprint(file: &CbinFile) -> u32 {
    let h = &file.header;
    let mut bytes = Vec::with_capacity(file.payload.len() + 40);
    bytes.extend_from_slice(&h.kind.tag());
    bytes.extend_from_slice(&h.format_version.to_le_bytes());
    bytes.extend_from_slice(&h.category_id.to_le_bytes());
    bytes.extend_from_slice(&h.schema_le.to_le_bytes());
    bytes.extend_from_slice(&h.schema_id.to_le_bytes());
    bytes.extend_from_slice(&h.reserved);
    bytes.extend_from_slice(&file.payload);
    crc32(&bytes)
}

#[cfg(test)]
mod tests {
    use super::super::presets::ProgramDecoded;
    use super::*;

    fn id(kind: SoundKind, stem: &str, size: u64, crc32: u32) -> SoundIdentity<'_> {
        SoundIdentity {
            kind,
            stem,
            size,
            crc32,
        }
    }

    #[test]
    fn copies_and_name_clashes_are_reported_apart_and_kinds_never_mix() {
        use SoundKind::{Piano, Sample};
        let items = [
            id(Piano, "Grand", 100, 1),
            id(Piano, "Grand copy", 100, 1),
            id(Piano, "GRAND", 120, 2),
            id(Sample, "Grand", 100, 1),
            id(Sample, "Pad", 50, 3),
            id(Sample, "Pad", 50, 3),
        ];
        let d = sound_duplicates(&items);
        let got: Vec<_> = d
            .iter()
            .map(|g| (g.reason, g.members.clone(), g.extra_bytes))
            .collect();
        assert_eq!(
            got,
            vec![
                (DuplicateReason::SameContent, vec![0, 1], 100),
                (DuplicateReason::SameContent, vec![4, 5], 50),
                (DuplicateReason::SameName, vec![0, 2], 0),
            ]
        );
        assert!(sound_duplicates(&[]).is_empty());
    }

    #[test]
    fn a_program_keeps_its_fingerprint_in_another_slot() {
        let mut p = ProgramDecoded::default();
        let a = p.to_cbin_file(0, 0).unwrap();
        let moved = p.to_cbin_file(5, 42).unwrap();
        assert_eq!(program_fingerprint(&a), program_fingerprint(&moved));
        p.piano.layer_a.name_hash = 123;
        let other = p.to_cbin_file(0, 0).unwrap();
        assert_ne!(program_fingerprint(&a), program_fingerprint(&other));
        assert_eq!(
            duplicate_sets([3, 1, 3, 2, 1]),
            vec![vec![0, 2], vec![1, 4]]
        );
    }
}
