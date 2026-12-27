//! Tagged constants against the words of the OS v1.66 images (`target/fw_unpacked/bank0_CODE.bin`,
//! local only). Without that file every test here prints a skip line and passes, so it proves
//! nothing on a machine without the image (run with `--nocapture` to see which).

use super::fw_env_settled::{settled_attack_coeff, settled_decay_release_coeff};
use super::fw_ladder::LadderCoefs;
use super::fw_ladder_tables::{ROW0, ROW1, ROW2, ROW4};
use super::*;
use crate::cbin::synth_raw::filter_model_of_type;
use crate::dsp_image::{self, ldr};
use nord_sharc::visa::{listing_line, parcels_le, tile};

const CODE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/fw_unpacked/bank0_CODE.bin"
);
/// Download indices of the images (order FX, PNO, ORG, SY1SY2, SMP).
pub(super) const PNO_IMAGE: usize = dsp_image::PNO;
pub(super) const ORG_IMAGE: usize = 2;

/// `bank0_CODE` of OS v1.66, `None` (with a skip line) when it is not there or is another version.
#[track_caller]
pub(super) fn arm_code() -> Option<Vec<u8>> {
    let Ok(code) = std::fs::read(CODE) else {
        nord_testskip::skip(format_args!("no {CODE}"));
        return None;
    };
    if code.len() != 5_499_504 {
        nord_testskip::skip(format_args!("{CODE} is not the OS v1.66 segment"));
        return None;
    }
    eprintln!("checked against {CODE}");
    Some(code)
}

/// Flat SRAM image of core 2 of a DSP image.
pub(super) fn core2(image: usize) -> Option<Vec<u8>> {
    let code = arm_code()?;
    Some(ldr::core_sram(dsp_image::image_of(&code, image).unwrap(), 1).unwrap())
}

/// Listing of the byte range `lo..hi` of an SRAM image.
pub(super) fn listing(sram: &[u8], lo: usize, hi: usize) -> String {
    let (insns, _) = tile(&parcels_le(&sram[lo..hi]));
    let mut at = lo;
    let mut out = String::new();
    for i in &insns {
        out.push_str(&listing_line(at, i));
        out.push('\n');
        at += 2 * i.len;
    }
    out
}

/// The listing line at byte offset `at` ends with `text`.
pub(super) fn has_line(listing: &str, at: usize, text: &str) -> bool {
    let head = format!("{at:#x} ");
    listing
        .lines()
        .any(|l| l.starts_with(&head) && l.ends_with(text))
}

fn dmf(sram: &[u8], a: u32) -> f32 {
    f32::from_bits(ldr::dm_word(sram, a))
}

#[test]
fn ladder_words_and_rows_equal_the_org_image() {
    let Some(org) = core2(ORG_IMAGE) else {
        return;
    };
    for (row, table) in [(0, &ROW0), (1, &ROW1), (2, &ROW2), (3, &ROW4)] {
        // the fourth row of the image block is not used by the stage
        let base = 0xC08E3 + 129 * if row == 3 { 4 } else { row };
        for (i, &w) in table.iter().enumerate() {
            assert_eq!(ldr::dm_word(&org, base + i as u32), w, "row {row} word {i}");
        }
    }
    let res = TablePos { idx: 64, fr: 0.0 };
    let co = LadderCoefs::new(0.0, res);
    assert_eq!(co.h1.to_bits(), ldr::dm_word(&org, 0xC28F4));
    assert_eq!((-co.h1).to_bits(), ldr::dm_word(&org, 0xC28F6));
    assert_eq!(co.h2.to_bits(), ldr::dm_word(&org, 0xC28F8));
    let q = 64.0 / 128.0;
    assert_eq!(co.kf, f32::from_bits(ROW4[0]) * (q * dmf(&org, 0xC28DA)));
}

#[test]
fn settled_rate_tables_equal_the_org_image_words() {
    let Some(org) = core2(ORG_IMAGE) else {
        return;
    };
    // The installer indexes the tables by a signed byte around `DM(0xC1358 / 0xC1359)`.
    let (att, dec) = (ldr::dm_word(&org, 0xC1358), ldr::dm_word(&org, 0xC1359));
    assert_eq!((att, dec), (0xB080D, 0xB090F));
    for i in -64..=64i32 {
        let a = ldr::dm_word(&org, att.wrapping_add_signed(i));
        let d = ldr::dm_word(&org, dec.wrapping_add_signed(i));
        assert_eq!(settled_attack_coeff(i as f32).to_bits(), a, "attack {i}");
        assert_eq!(
            settled_decay_release_coeff(i as f32).to_bits(),
            d,
            "decay {i}"
        );
    }
}

#[test]
fn rate_index_is_the_signed_byte_3_of_the_installer_listing() {
    let Some(org) = core2(ORG_IMAGE) else {
        return;
    };
    let text = listing(&org, 0x24E41E, 0x24E500);
    assert!(has_line(&text, 0x24E434, "R15 = DM(0xc135a)"), "{text}");
    assert!(has_line(&text, 0x24E444, "R0 = CLIP R0 BY R15"), "{text}");
    assert!(
        has_line(&text, 0x24E448, "R11 = FEXT R0 BY 24:8 (SE)"),
        "{text}"
    );
    let limit = ldr::dm_word(&org, 0xC135A) as i32;
    assert_eq!(limit, 0x4000_0000);
    assert_eq!(rate_index_from_word(i32::MAX), limit >> 24);
    assert_eq!(rate_index_from_word(i32::MIN), -limit >> 24);
    assert_eq!(rate_index_from_word(0x12FF_FFFF), 0x12);
}

#[test]
fn filter_type_stages_equal_the_arm_stage_table() {
    let Some(arm) = arm_code() else {
        return;
    };
    // Seven words: the stage of `kFltType` 0..=5, then the stage of a filter that is off.
    let stage = |t: usize| {
        let at = 0x2F72F0 + 4 * t;
        u32::from_le_bytes(arm[at..at + 4].try_into().unwrap())
    };
    let pc = |kind: FwFilterType| match kind {
        FwFilterType::Lp2 => 0x12_53bd,
        FwFilterType::Lp4 => 0x12_566e,
        FwFilterType::Ladder => 0x12_549d,
        FwFilterType::Stage3 => 0x12_57b2,
        FwFilterType::Bp4 => 0x12_5913,
        FwFilterType::Hp4 => 0x12_5a50,
    };
    for raw in 0..6u8 {
        let want = if raw == 3 {
            FwFilterType::Stage3
        } else {
            FwFilterType::from_model_stages(filter_model_of_type(u32::from(raw)))
        };
        assert_eq!(stage(usize::from(raw)), pc(want), "type {raw}");
    }
    assert_eq!(stage(6), 0x12_5b79);
}
