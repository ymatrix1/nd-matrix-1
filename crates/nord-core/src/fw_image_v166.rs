//! Test support: `bank0_CODE` of the user's OS v1.66 update file (`NS4_OS_UPDATE_166`, local,
//! never committed), for tests that compare a constant with the image it was read from (D128), and
//! the user's factory backup.

use crate::cbin::Ns4BackupArchive;
use std::fs::File;
use std::path::{Path, PathBuf};

/// The factory backup of `.reference/` or `NS4_FACTORY_BACKUP`, `None` when absent (D20).
#[track_caller]
pub(crate) fn factory_bank() -> Option<(Ns4BackupArchive, File)> {
    let path = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
        || {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
        },
        PathBuf::from,
    );
    if !path.is_file() {
        nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
        return None;
    }
    let archive = Ns4BackupArchive::open(&path).unwrap();
    let file = File::open(&path).unwrap();
    Some((archive, file))
}

/// ARM address of the first byte of `bank0_CODE`.
const BASE: u32 = 0xC000_0000;

/// The image, or `None` (with a note) when `NS4_OS_UPDATE_166` is unset. A named file that cannot
/// be read, or holds another OS version, fails the test.
#[track_caller]
pub(crate) fn code() -> Option<Code> {
    let Some(path) = std::env::var_os("NS4_OS_UPDATE_166") else {
        nord_testskip::skip("NS4_OS_UPDATE_166 unset: needs the OS v1.66 update file");
        return None;
    };
    let (code, version) = crate::dsp_image::bank0_code_and_version(Path::new(&path)).unwrap();
    assert_eq!(version, Some(166), "NS4_OS_UPDATE_166 is not OS v1.66");
    Some(Code(code))
}

/// For each of the OS v1.66 and v1.68 update files that is named (`NS4_OS_UPDATE_166`, `_168`):
/// the `len` bytes at that version's `offsets` entry hash to `check` and occur once in the image.
#[track_caller]
pub(crate) fn assert_block_in_both_versions(
    offsets: [usize; 2],
    len: usize,
    check: u64,
    hash: impl Fn(&[u8]) -> u64,
) {
    for (var, at) in ["NS4_OS_UPDATE_166", "NS4_OS_UPDATE_168"]
        .into_iter()
        .zip(offsets)
    {
        let Some(path) = std::env::var_os(var) else {
            nord_testskip::skip(format_args!("{var} unset: that version is not checked"));
            continue;
        };
        let code = crate::dsp_image::bank0_code(Path::new(&path)).unwrap();
        let block = &code[at..at + len];
        assert_eq!(hash(block), check, "{var}");
        assert_eq!(
            code.windows(len).filter(|w| *w == block).count(),
            1,
            "{var}"
        );
    }
}

/// The bytes of `bank0_CODE`, read by ARM address.
pub(crate) struct Code(Vec<u8>);

impl Code {
    /// The whole of `bank0_CODE`.
    pub(crate) fn all(&self) -> &[u8] {
        &self.0
    }

    pub(crate) fn bytes(&self, address: u32, len: usize) -> &[u8] {
        let at = (address - BASE) as usize;
        &self.0[at..at + len]
    }

    /// `count` little-endian words from `address`.
    pub(crate) fn words(&self, address: u32, count: usize) -> Vec<u32> {
        self.bytes(address, 4 * count)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect()
    }

    /// The A32 instruction word at `address`.
    pub(crate) fn instruction(&self, address: u32) -> u32 {
        self.words(address, 1)[0]
    }

    /// The immediate operand of the A32 data-processing instruction at `address`: an 8-bit value
    /// rotated right by twice the 4-bit rotate field.
    pub(crate) fn immediate(&self, address: u32) -> u32 {
        let word = self.instruction(address);
        assert_eq!(word >> 25 & 7, 1, "no immediate operand at {address:#x}");
        (word & 0xFF).rotate_right((word >> 8 & 0xF) * 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `mov r0, #0x3F0` (rotated immediate) and the little-endian word order.
    #[test]
    fn words_and_immediates_are_read_by_address() {
        let code = Code(0xE3A0_0E3Fu32.to_le_bytes().to_vec());
        assert_eq!(code.instruction(BASE), 0xE3A0_0E3F);
        assert_eq!(code.immediate(BASE), 0x3F0);
    }
}
