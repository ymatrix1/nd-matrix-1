//! Checks of the tagged values of the SUPER 2..4 stage (image gated ones print when they run).

use super::super::tests_image::for_each_image;
use super::*;

#[test]
fn the_stage_constants_are_the_listing_words() {
    for_each_image(|img| {
        assert_eq!(img.imm(0x249326), SPREAD_OFFSET.to_bits());
        assert_eq!(img.imm(0x249376), SPREAD_SCALE.to_bits());
        let voices = format!("LCNTR = {SUPER24_VOICES}");
        assert!(img.insn(0x249456).ends_with(&voices));
        // the `FEXT` control word of the FIR phase: `len << 6 | pos`
        let field = img.imm(0x24943C);
        assert_eq!((field & 0x3F, 1 << (field >> 6)), (23, FIR_PHASES));
    });
}

#[test]
fn the_stage_sets_sign_extension_and_reads_int16_samples_signed() {
    // `MODE1.SSE` is bit 14
    for_each_image(|img| {
        assert!(img.insn(0x24B720).starts_with("BIT SET MODE1"));
        assert_ne!(img.imm(0x24B720) & 0x4000, 0);
    });
    let t = Super24Tables {
        rows: vec![],
        wave: vec![0x8000_8000; 8],
        fir: vec![0x1000_0000; 8 * FIR_PHASES as usize],
        lattice: [0.0; 5],
    };
    let y = voice_value(&t, 0, 0, 4);
    assert!(y < 0.0, "a negative sample reads negative: {y}");
}

#[test]
fn the_pitch_word_table_of_the_image_holds_the_sy_increment() {
    // the entry of MIDI 60 of the table behind `DM(0xC1F79)`: cycles per SY frame, not per stage
    // sample (half of it) or doubled
    for_each_image(|img| {
        let word = f32::from_bits(img.dm(img.dm(0xC1476)));
        let i_sy = 261.625_58 / 43_402.344;
        assert!((word / i_sy - 1.0).abs() < 5e-3, "{word} against {i_sy}");
    });
}

#[test]
fn the_band_and_the_fade_follow_the_sy_increment() {
    let t = tables();
    let (dt, i_sy) = (0.001, 0.1);
    let mut st = Super24State::default();
    let _ = sample_on(t, &mut st, dt, i_sy, 0.0);
    let idx = band_index(i_sy);
    assert_ne!(idx, band_index(2.0 * i_sy));
    let (offset, count) = (t.rows[4 * idx] as usize, t.rows[4 * idx + 1] as usize);
    let sum: f32 = st
        .phase
        .iter()
        .map(|&p| voice_value(t, p, offset, count))
        .sum();
    assert_eq!(st.held.to_bits(), (sum * 0.25 * fade(i_sy)).to_bits());
}
