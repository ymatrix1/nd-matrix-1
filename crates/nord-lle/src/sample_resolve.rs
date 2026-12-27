//! Which `.nsmp4` files the recalled program plays: the sample id of each synth layer as the
//! booted ARM holds it, matched against the user's own sound library (`.ns4b`) by the firmware's
//! name hash. File data is read at run time and never committed (D20).

use crate::sample_bind::{flagged_layers, ENTRIES_PER_LAYER, SYNTH_LAYERS};
use nord_arm::machine::Machine;
use nord_core::cbin::Ns4BackupArchive;
use std::fs::File;
use std::path::Path;

/// ARM RAM word holding the sample id of synth layer A of the recalled program, and the distance
/// to the next layer's.
///
/// EMPIRICAL (OS v1.66): the name hash of the program's sample was found at these words after the
/// boot for `Acoustic Guitar` (A), `Pillow Fight` (B, C) and `Soul Bass Split` (A, B, C); the
/// structure around them is not decoded. A wrong address reads an id no file has, which is
/// reported, not guessed.
pub const LAYER_SAMPLE_ID: u32 = 0x90FC_EE64;
pub const LAYER_SAMPLE_STRIDE: u32 = 0x2040;

/// `(layer, sample id)` of every synth layer with its SAMPLE flag set (0 = A).
pub fn program_sample_ids(m: &mut Machine) -> Vec<(usize, u32)> {
    let mut layers: Vec<usize> = flagged_layers(m)
        .into_iter()
        .map(|e| (e / ENTRIES_PER_LAYER) as usize)
        .filter(|l| *l < SYNTH_LAYERS)
        .collect();
    layers.dedup();
    layers
        .into_iter()
        .map(|l| {
            (
                l,
                m.read32(LAYER_SAMPLE_ID + LAYER_SAMPLE_STRIDE * l as u32),
            )
        })
        .collect()
}

/// The files of a program's sample layers, and what could not be found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    /// `(layer, file bytes)`.
    pub files: Vec<(usize, Vec<u8>)>,
    /// One line per layer: the archive entry taken, or why the layer has none.
    pub notes: Vec<String>,
}

/// Reads the `.nsmp4` of each `(layer, id)` from the library at `path`.
pub fn from_library(path: &Path, ids: &[(usize, u32)]) -> Result<Resolved, String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let archive = Ns4BackupArchive::open(path).map_err(|e| err(&e))?;
    let mut file = File::open(path).map_err(|e| err(&e))?;
    let mut out = Resolved::default();
    for &(layer, id) in ids {
        let name = ['A', 'B', 'C'].get(layer).copied().unwrap_or('?');
        match archive.find_sample_by_id(id) {
            Some(entry) => {
                let entry = entry.name.clone();
                let bytes = archive.read_entry(&mut file, &entry).map_err(|e| err(&e))?;
                out.notes.push(format!("sample layer {name}: {entry}"));
                out.files.push((layer, bytes));
            }
            None => out.notes.push(format!(
                "sample layer {name}: no sample with id {id:#010x} in {}, layer left silent",
                path.display()
            )),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_bind::{FLAG, LAYER_TABLE};

    #[test]
    fn only_flagged_layers_are_asked_for_their_id() {
        let mut m = Machine::new();
        m.bus.mem.map(0x9000_0000, 0x0100_0000);
        // layer B only: table entry 2
        let obj = 0x9000_1000;
        m.write32(LAYER_TABLE + 4 * ENTRIES_PER_LAYER, obj);
        m.write32(obj + FLAG, 1);
        m.write32(LAYER_SAMPLE_ID, 0x11);
        m.write32(LAYER_SAMPLE_ID + LAYER_SAMPLE_STRIDE, 0x22);
        assert_eq!(program_sample_ids(&mut m), [(1, 0x22)]);
    }

    #[test]
    fn a_library_that_does_not_open_names_itself() {
        let e = from_library(Path::new("no/such.ns4b"), &[(0, 1)]).unwrap_err();
        assert!(e.starts_with("no/such.ns4b: "), "{e}");
    }
}
