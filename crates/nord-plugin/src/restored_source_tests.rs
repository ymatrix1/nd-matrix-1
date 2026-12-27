//! Issues #1222 / #1779: a reopened project gets back a sound that is not in its library file.

use crate::auto_library::support::two_program_backup;
use crate::auto_library::LibrarySource;
use crate::library_off_tests::{block, initialize};
use crate::NdMatrix1Plugin;
use nih_plug::prelude::*;

/// The smallest `.npno` that decodes: the headers, one channel and no strokes.
fn npno() -> Vec<u8> {
    let mut raw = vec![0u8; 0x800];
    raw[0..4].copy_from_slice(b"CBIN");
    raw[4] = 1;
    raw[8..12].copy_from_slice(b"npno");
    raw[0x2C..0x30].copy_from_slice(b"CNSP");
    raw[0x064B] = 1;
    raw
}

#[test]
fn a_dropped_piano_file_is_loaded_again_on_reopen() {
    let library = two_program_backup("dropped-file");
    let file = library.with_extension("npno");
    std::fs::write(&file, npno()).unwrap();
    let plugin = || NdMatrix1Plugin {
        library_source: LibrarySource::Path(library.clone()),
        ..Default::default()
    };
    let mut a = plugin();
    initialize(&mut a);
    a.params
        .library_state
        .record(|s| s.banks[0] = Some(file.display().to_string()));
    let blob = a.params.serialize_fields();

    let mut b = plugin();
    b.params.deserialize_fields(&blob);
    initialize(&mut b);
    block(&mut b);
    let _ = std::fs::remove_file(&library);
    let _ = std::fs::remove_file(&file);
    assert!(b.loaded.pianos[0].is_some(), "Piano A is silent");
}
