//! `.ns4b` archives: the directory, entry reads, the slot indexes and a rewrite.

use crate::mutate::fuzz;
use nord_core::cbin::{
    rewrite_backup, stored_archive, EntryEdit, Ns4BackupArchive, PresetIndex, SlotIndex,
};
use std::io::Cursor;

fn fixture() -> Vec<u8> {
    let mut program = vec![0u8; 876];
    program[0..4].copy_from_slice(b"CBIN");
    program[4] = 1;
    program[8..12].copy_from_slice(b"ns4p");
    stored_archive(&[
        ("meta.xml", b"<backup/>".as_slice()),
        ("Program/Bank A/One.ns4p", &program),
        ("Live/Live 1.ns4l", &program),
        ("Synth Preset/Bank 1/Pad.ns4y", &program),
    ])
    .unwrap()
}

/// The same archive with a ZIP64 end record and locator in front of a saturated end record.
fn zip64_fixture() -> Vec<u8> {
    let mut a = fixture();
    let eocd = a.split_off(a.len() - 22);
    let z64_at = a.len() as u64;
    let count = u64::from(u16::from_le_bytes([eocd[10], eocd[11]]));
    let word = |i: usize| u64::from(u32::from_le_bytes(eocd[i..i + 4].try_into().unwrap()));
    a.extend_from_slice(b"PK\x06\x06");
    a.extend_from_slice(&44u64.to_le_bytes());
    a.extend_from_slice(&[0; 12]);
    for v in [count, count, word(12), word(16)] {
        a.extend_from_slice(&v.to_le_bytes());
    }
    a.extend_from_slice(b"PK\x06\x07\0\0\0\0");
    a.extend_from_slice(&z64_at.to_le_bytes());
    a.extend_from_slice(&1u32.to_le_bytes());
    let mut end = eocd;
    end[8..20].fill(0xFF);
    a.extend_from_slice(&end);
    a
}

fn read_all(bytes: &[u8]) {
    let Ok(archive) = Ns4BackupArchive::from_bytes(bytes) else {
        return;
    };
    let mut r = Cursor::new(bytes);
    for i in 0..archive.entries().len() {
        let _ = archive.read_entry_by_index(&mut r, i);
    }
    let _ = archive.read_manifest(&mut r);
    let _ = SlotIndex::read(&archive, &mut r);
    let _ = PresetIndex::read(&archive, &mut r);
    let edit = EntryEdit::Put {
        name: "Program/Bank A/One.ns4p".into(),
        data: vec![0; 16],
    };
    let _ = rewrite_backup(&archive, &mut r, &mut std::io::sink(), &[edit]);
}

#[test]
fn backup_archives_never_panic() {
    let fixtures = [fixture(), zip64_fixture()];
    assert!(Ns4BackupArchive::from_bytes(&fixtures[1])
        .unwrap()
        .is_zip64());
    fuzz("ns4b", &fixtures, 6_000, read_all);
}
