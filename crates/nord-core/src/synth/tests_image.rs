//! Reads tagged constants out of the user's OS update file, for the image gated tests.
//!
//! `NS4_OS_UPDATE_166` / `_168` / `NS4_OS_UPDATES` name the file (`dsp_image::test_matrix`);
//! without one a test prints `skipped: no file` and proves nothing. Only scalar words are read.

use crate::dsp_image::{self, ldr, test_matrix::for_each_update};
use nord_sharc::visa::{decode_text, parcels_le, tile};

/// One update file: the ARM code and the SRAM of PNO core 2 (the stage code and its DM words).
pub(super) struct Image {
    pub ver: u32,
    code: Vec<u8>,
    sram: Vec<u8>,
}

impl Image {
    /// Listing text of the instruction at byte address `addr`.
    pub fn insn(&self, addr: u32) -> String {
        let at = addr as usize;
        let (insns, _) = tile(&parcels_le(&self.sram[at..at + 12]));
        decode_text(&insns[0])
    }

    /// The last hex immediate of the instruction at `addr`.
    pub fn imm(&self, addr: u32) -> u32 {
        let text = self.insn(addr);
        immediate(&text).unwrap_or_else(|| panic!("no immediate at {addr:#x}"))
    }

    /// DM word `a` of the loader data.
    pub fn dm(&self, a: u32) -> u32 {
        ldr::dm_word(&self.sram, a)
    }

    /// ARM word at load address `addr` of `bank0_CODE`.
    pub fn arm(&self, addr: u32) -> u32 {
        let at = (addr - 0xC000_0000) as usize;
        u32::from_le_bytes(self.code[at..at + 4].try_into().expect("four bytes"))
    }

    /// True when `bank0_CODE` holds `word` at a word aligned address.
    pub fn arm_has(&self, word: u32) -> bool {
        self.code
            .as_chunks::<4>()
            .0
            .iter()
            .any(|w| u32::from_le_bytes(*w) == word)
    }
}

fn immediate(text: &str) -> Option<u32> {
    let hex = text.rsplit_once("0x")?.1;
    let end = hex
        .find(|c: char| !c.is_ascii_hexdigit())
        .unwrap_or(hex.len());
    u32::from_str_radix(&hex[..end], 16).ok()
}

/// Runs `f` on every configured update file and says so on stderr.
pub(super) fn for_each_image(mut f: impl FnMut(&Image)) {
    for_each_update(|ver, path| {
        let code = dsp_image::bank0_code(path).expect("bank0_code");
        let pno = dsp_image::image_of(&code, dsp_image::PNO).expect("PNO image");
        let sram = ldr::core_sram(pno, 1).expect("core 2");
        eprintln!("checking against the image of OS {ver}");
        f(&Image { ver, code, sram });
    });
}

#[test]
fn the_immediate_is_the_last_hex_word_of_the_text() {
    assert_eq!(immediate("R12 = 0x3f7fbe77"), Some(0x3f7f_be77));
    assert_eq!(immediate("R4 = DM(0xc1478), R1 = 0x0"), Some(0));
    assert_eq!(immediate("RTS"), None);
}
