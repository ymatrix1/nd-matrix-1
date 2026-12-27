//! Fixed inputs for what the fuzz cases found.

use crate::alloc::{largest_request, limit};
use nord_core::cbin::{
    rewrite_backup, stored_archive, EntryEdit, NpnoInstrument, Ns4BackupArchive,
};
use nord_core::piano::npno_level::NpnoLevel;
use nord_core::piano::NpnoSound;
use std::io::Cursor;

fn archive() -> Vec<u8> {
    stored_archive(&[("a", b"1234".as_slice()), ("b", b"5678")]).unwrap()
}

fn assert_bounded(len: usize, f: impl FnOnce()) {
    let largest = largest_request(f);
    assert!(largest <= limit(len), "{largest} bytes for {len} of input");
}

#[test]
fn an_entry_offset_past_the_directory_is_an_error_not_a_panic() {
    let mut bytes = archive();
    let cd = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    bytes[cd + 42..cd + 46].copy_from_slice(&0x7FFF_FFFFu32.to_le_bytes());
    let parsed = Ns4BackupArchive::from_bytes(&bytes).unwrap();
    let edit = EntryEdit::Remove { name: "b".into() };
    let mut out = Vec::new();
    assert!(rewrite_backup(&parsed, &mut Cursor::new(&bytes), &mut out, &[edit]).is_err());
}

#[test]
fn a_huge_entry_count_does_not_size_the_entry_list() {
    let mut bytes = archive();
    let end = bytes.len() - 22;
    bytes[end + 8..end + 12].copy_from_slice(&[0xFE, 0xFF, 0xFE, 0xFF]);
    assert_bounded(bytes.len(), || {
        let _ = Ns4BackupArchive::from_bytes(&bytes);
    });
}

#[test]
fn huge_npno_key_counts_do_not_size_the_key_list() {
    let mut bytes = vec![0u8; 0x0756];
    bytes[..5].copy_from_slice(b"CBIN\x01");
    bytes[8..12].copy_from_slice(b"npno");
    bytes[0x2C..0x30].copy_from_slice(b"CNSP");
    bytes[0x064C..0x064E].copy_from_slice(&[0, 1]);
    bytes[0x064E..0x074E].fill(0xFF);
    assert_bounded(bytes.len(), || {
        NpnoInstrument::parse(&bytes).unwrap();
    });
}

#[test]
fn a_huge_stroke_count_of_one_root_does_not_size_its_stroke_list() {
    let mut bytes = vec![0u8; 0x1000];
    // the total and the count of root 0, which every key maps to
    bytes[0x064E..0x0656].fill(0xFF);
    assert_bounded(bytes.len(), || {
        assert!(NpnoLevel::parse(&bytes).is_none());
    });
}

#[test]
fn strokes_sharing_their_pages_are_not_decoded_over_and_over() {
    const STROKES: usize = 64;
    let pages = 0x0756 + STROKES * 0x76;
    let mut bytes = vec![0u8; pages + 8 * 1022];
    bytes[..5].copy_from_slice(b"CBIN\x01");
    bytes[8..12].copy_from_slice(b"npno");
    bytes[0x2C..0x30].copy_from_slice(b"CNSP");
    bytes[0x064D] = STROKES as u8;
    for k in 0..STROKES {
        let rec = 0x0756 + k * 0x76;
        bytes[rec + 8..rec + 12].copy_from_slice(&((pages - 0x2C) as u32).to_be_bytes());
        bytes[rec + 19] = 8;
    }
    for page in bytes[pages..].chunks_mut(1022) {
        page[1] = 1;
    }
    let err = NpnoSound::from_npno_bytes(&bytes).unwrap_err();
    assert!(err.contains("page bytes"), "{err}");
}
