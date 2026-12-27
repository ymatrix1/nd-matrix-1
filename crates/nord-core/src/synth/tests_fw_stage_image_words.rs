//! The tagged synth constants against the words of the SHARC images of the user's own update
//! (`target/fw_unpacked/bank0_CODE.bin`, OS v1.66). The literals are read from the source text, so
//! an edit of a constant fails here. Without the file the tests print a skip line and pass.
//!
//! An address at or above `0x240000` is the byte offset of a 48 bit immediate load in the flat
//! SRAM image (the listing addresses of the doc comments). The others are DM word addresses.

use crate::dsp_image::{self, ldr};

/// `(image index in the download chain, core index)`; the order is FX, PNO, ORG, SY1SY2, SMP.
type Core = (usize, usize);
const ORG2: Core = (2, 1);
const PNO1: Core = (1, 0);
const PNO2: Core = (1, 1);

#[track_caller]
fn sram(core: Core) -> Option<Vec<u8>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/fw_unpacked/bank0_CODE.bin"
    );
    let Ok(code) = std::fs::read(path) else {
        nord_testskip::skip(format_args!("{path} is absent, no image word was compared"));
        return None;
    };
    let image = dsp_image::image_of(&code, core.0).expect("five DSP images");
    Some(ldr::core_sram(image, core.1).expect("loader stream"))
}

/// The 32 bit immediate of the Type 17a instruction at byte offset `at`.
fn imm(sram: &[u8], at: u32) -> u32 {
    let at = at as usize;
    let p = |i: usize| u16::from_le_bytes([sram[at + 2 * i], sram[at + 2 * i + 1]]);
    // group 000, opcode 0x0F, long form
    assert_eq!(p(0) & 0xFF80, 0x0F00, "no 32 bit load at {at:#x}");
    u32::from(p(1)) << 16 | u32::from(p(2))
}

/// The words of the literal(s) of `const name` in `src`: `0x..` as is, other numbers as the bits
/// of the declared type.
fn words(src: &str, name: &str) -> Vec<u32> {
    let start = src
        .match_indices(&format!("const {name}:"))
        .next()
        .unwrap_or_else(|| panic!("const {name} not found"))
        .0;
    let decl = &src[start..];
    let eq = decl.find('=').expect("initialiser");
    let integer = ["u32", "i32", "usize"]
        .iter()
        .any(|t| decl[..eq].contains(t));
    let body = &decl[eq + 1..eq + decl[eq..].find(';').expect("end of const")];
    let out: Vec<u32> = body
        .split(|c: char| c.is_whitespace() || "[](),".contains(c))
        .filter(|t| {
            t.trim_start_matches('-')
                .starts_with(|c: char| c.is_ascii_digit())
        })
        .map(|t| {
            let t = t.replace('_', "");
            match t.strip_prefix("0x") {
                Some(h) => u32::from_str_radix(h, 16).expect("hex"),
                None if integer => t.parse().expect("integer"),
                None => t.parse::<f32>().expect("float").to_bits(),
            }
        })
        .collect();
    assert!(!out.is_empty(), "no literal in const {name}");
    out
}

fn check_loads(sram: &[u8], src: &str, loads: &[(&str, u32)]) {
    for &(name, at) in loads {
        assert_eq!(words(src, name), [imm(sram, at)], "{name} at {at:#x}");
    }
}

#[test]
fn shape_stage_constants_are_the_image_words() {
    let Some(m) = sram(ORG2) else { return };
    // the parabola helper word as `fw_pure` holds it (`fw_shape.rs` holds a rounded 4 / 3)
    check_loads(
        &m,
        include_str!("fw_pure.rs"),
        &[("FOUR_THIRDS", 0x24_A3A8)],
    );
    let shape34 = include_str!("fw_shape34.rs");
    check_loads(
        &m,
        shape34,
        &[
            ("BIAS_K", 0x24_29B6),
            ("WIDTH_K0", 0x24_1F24),
            ("TWO_OVER_PI", 0x24_1F86),
            ("NEG_PI_4", 0x24_1F92),
            ("BUMP_K", 0x24_20B8),
        ],
    );
    for (name, at) in [
        ("C12", 0xC_1E0E),
        ("C14", 0xC_1E10),
        ("C16", 0xC_1E12),
        ("C18", 0xC_1E14),
    ] {
        assert_eq!(words(shape34, name), [ldr::dm_word(&m, at)], "{name}");
    }
    println!("compared the SHAPE constants with the image");
}

#[test]
fn sine_stage_constants_are_the_image_words() {
    let Some(m) = sram(ORG2) else { return };
    check_loads(
        &m,
        include_str!("fw_sine3.rs"),
        &[
            ("WIDTH_FADE", 0x24_6F66),
            ("TWO_OVER_PI", 0x24_6F80),
            ("PI", 0x24_6FE0),
            ("TWO_THIRDS", 0x24_7136),
        ],
    );
    let hp = include_str!("fw_sine_hp.rs");
    check_loads(
        &m,
        hp,
        &[
            ("EPS", 0x24_1BD4),
            ("TEN", 0x24_1BB6),
            ("INV_TWO_PI", 0x24_1C2E),
            ("PI", 0x24_1C5A),
            ("TWO_THIRDS", 0x24_1CF8),
        ],
    );
    let poly = [0x24_1BEC, 0x24_1BF6, 0x24_1C04, 0x24_1C12].map(|at| imm(&m, at));
    assert_eq!(words(hp, "POLY"), poly);
    let warps = include_str!("fw_sine_warps.rs");
    check_loads(
        &m,
        warps,
        &[
            ("WIDTH_FADE", 0x24_68C6),
            ("FADE_A", 0x24_688A),
            ("FADE_B", 0x24_6894),
            ("FADE_C", 0x24_68A0),
            ("GAIN_CEIL", 0x24_65B0),
            ("GAIN_NUM", 0x24_65D0),
            ("RES_TOP", 0x24_5EAE),
            ("RES_DAMP", 0x24_5EC6),
        ],
    );
    for (name, at) in [
        ("SINE_C12", 0xC_1E0E),
        ("SINE_C14", 0xC_1E10),
        ("SINE_C16", 0xC_1E12),
        ("SINE_C18", 0xC_1E14),
    ] {
        assert_eq!(words(warps, name), [ldr::dm_word(&m, at)], "{name}");
    }
    println!("compared the SINE constants with the image");
}

#[test]
fn sub_noise_and_saw_constants_are_the_image_words() {
    let Some(m) = sram(ORG2) else { return };
    check_loads(
        &m,
        include_str!("fw_rare.rs"),
        &[
            ("SUB1_MIX", 0x24_333C),
            ("SS6_SLOPE", 0x24_6226),
            ("SS6_TOP", 0x24_622E),
            ("SS6_DAMP", 0x24_6246),
        ],
    );
    check_loads(
        &m,
        include_str!("fw_misc.rs"),
        &[
            ("PINK_SCALE", 0x24_44EC),
            ("LP_COEF", 0x24_4540),
            ("LP_GAIN", 0x24_4560),
        ],
    );
    check_loads(&m, include_str!("fw_sub.rs"), &[("SUB_MIX", 0x24_3084)]);
    check_loads(
        &m,
        include_str!("hw_saw.rs"),
        &[("SAW_B", 0x24_A050), ("SAW_C", 0x24_A05C)],
    );
    let laws = include_str!("fw_stages/laws.rs");
    check_loads(
        &m,
        laws,
        &[
            ("SQUARE_AMP", 0x24_35F4),
            ("SQUARE_FADE", 0x24_35A6),
            ("SPREAD_OFFSET", 0x24_3B48),
            ("SPREAD_SCALE", 0x24_3B5A),
        ],
    );
    assert_eq!(words(laws, "NOISE_INC"), [ldr::dm_word(&m, 0xE_08C9)]);
    assert_eq!(words(laws, "NOISE_SEED"), [ldr::dm_word(&m, 0xB_2EF9)]);
    let octaves = [0xC_1596, 0xC_1597, 0xC_1598].map(|a| ldr::dm_word(&m, a));
    assert_eq!(words(laws, "MULTI_OCTAVES"), octaves);
    println!("compared the sub, noise, saw and unison constants with the image");
}

#[test]
fn lfo_and_glide_words_are_the_image_words() {
    let (Some(org), Some(pno1), Some(pno2)) = (sram(ORG2), sram(PNO1), sram(PNO2)) else {
        return;
    };
    let lfo = include_str!("fw_lfo.rs");
    check_loads(&pno1, lfo, &[("SH_MULT", 0x24_2432), ("SH_INC", 0x24_2438)]);
    // record word 4 of the first LFO record
    assert_eq!(words(lfo, "SMOOTH_COEF"), [ldr::dm_word(&org, 0xC_13AA)]);
    // the distance weight of the glide law is a Q31 word
    let q31 = f64::from(ldr::dm_word(&pno2, 0xE_0034)) / 2_147_483_648.0;
    let glide = include_str!("fw_glide.rs");
    let line = glide
        .lines()
        .find(|l| l.starts_with("const PER_SEMITONE"))
        .expect("PER_SEMITONE");
    let value: f64 = line
        .split(['=', ';'])
        .nth(1)
        .and_then(|v| v.trim().parse().ok())
        .expect("a number");
    assert!((value - q31).abs() < 1e-9, "{value} vs {q31}");
    println!("compared the LFO and glide words with the image");
}

#[test]
fn lane_phase_frames_start_at_the_cited_word() {
    let Some(m) = sram(PNO2) else { return };
    let src = include_str!("p_start_phases.rs");
    let (base, stride) = (words(src, "LANE_BASE")[0], words(src, "LANE_STRIDE")[0]);
    let lanes = words(src, "LANE_WORDS")[0];
    // channel c holds c times channel 1, and channel 0 zeros
    let shaped = |at: u32| {
        let unit = ldr::dm_word(&m, at + stride);
        unit != 0 && (0..16u32).all(|c| ldr::dm_word(&m, at + stride * c) == unit.wrapping_mul(c))
    };
    assert!(
        (0..lanes).all(|i| shaped(base + i)),
        "lane words at {base:#x}"
    );
    assert!(!shaped(base - 1), "the block starts before {base:#x}");
    println!("compared the lane phase frames with the image");
}
