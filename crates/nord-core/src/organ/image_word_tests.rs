//! Organ constants against the user's own OS update files (`docs/research/organ-verified-tags.md`).
//!
//! `NS4_WAVE_TABLES` names one update for the DSP image words; `NS4_OS_UPDATE_166` and
//! `NS4_OS_UPDATE_168` name both versions for the ARM tables. A test returns early, with a note,
//! without its file.

use super::b3_bass_fw::B3_INSTALL_DELTA;
use crate::dsp_image::{self, ldr};
use std::path::Path;

#[track_caller]
fn update(env: &str) -> Option<Vec<u8>> {
    let Ok(path) = std::env::var(env) else {
        nord_testskip::skip(format_args!(
            "{env} unset: skipping a test that needs the OS update file"
        ));
        return None;
    };
    Some(dsp_image::bank0_code(Path::new(&path)).expect("readable update file"))
}

/// Core 1 data memory of the PNO image of `NS4_WAVE_TABLES`.
fn pno_sram() -> Option<Vec<u8>> {
    let code = update(crate::render_opts_wave::WAVE_TABLES_ENV)?;
    let pno = dsp_image::image_of(&code, dsp_image::PNO).expect("PNO image");
    Some(ldr::core_sram(pno, 0).expect("core 1"))
}

#[test]
fn the_pitch_ladder_and_tune_words_are_the_image_words() {
    let Some(sram) = pno_sram() else { return };
    for (dm, want) in (0x9_5172..).zip(super::b3_wheels::PHASE_INC) {
        assert_eq!(ldr::dm_word(&sram, dm), want, "DM {dm:#x}");
    }
    let fine = u64::from(ldr::dm_word(&sram, 0xB_33B8));
    assert_eq!(fine, super::b3_wheels::FINE_WORD);
    assert_eq!(
        ldr::dm_word(&sram, 0xC_27C5),
        super::firmware_bank::DEFAULT_TUNE_WORD
    );
}

#[test]
fn the_wheel_table_harmonics_rebuild_the_image_tables() {
    let Some(sram) = pno_sram() else { return };
    let built = super::b3_wheels::B3Wheels::new();
    for (table, (dm, bound)) in
        built
            .tables
            .iter()
            .zip([(0xB_314B, 4.3e-3), (0xB_31CC, 5e-6), (0xB_324D, 5e-6)])
    {
        let worst = (0..129u32)
            .map(|i| (table[i as usize] - f32::from_bits(ldr::dm_word(&sram, dm + i))).abs())
            .fold(0.0f32, f32::max);
        println!("DM {dm:#x}: max error {worst:.2e}");
        assert!(worst < bound, "DM {dm:#x}: {worst}");
    }
}

#[test]
fn the_bass_generator_words_below_note_36_are_zero_in_the_image() {
    let Some(sram) = pno_sram() else { return };
    // `DM 0x95122` is note 36; the twelve words below it would be notes 24..=35
    for dm in 0x9_5116..0x9_5122 {
        assert_eq!(ldr::dm_word(&sram, dm), 0, "DM {dm:#x}");
    }
}

#[test]
fn the_vox_note_steepness_is_the_fit_of_the_image() {
    let Some(sram) = pno_sram() else { return };
    for k in 0..84u32 {
        let want = f32::from_bits(ldr::dm_word(&sram, 0x9_5CC6 + k));
        let got = (super::vox_bank::COEF_BASE * (-f64::from(k) / 12.0).exp2()) as f32;
        assert!((got / want - 1.0).abs() < 1e-5, "note {k}: {got} {want}");
    }
}

#[test]
fn the_b3_install_state_holds_the_boot_swell_word() {
    use super::output_level::{swell_word, SWELL_DEFAULT};
    let mut machine = super::b3_bass_fw::Machine::new();
    machine.load_image(B3_INSTALL_DELTA);
    assert_eq!(
        machine.rd(0xB_44CD),
        swell_word(SWELL_DEFAULT).to_bits(),
        "DM 0xB44CD"
    );
}

/// The located ARM tables: every loader checks its block's fingerprint, so a load is the proof
/// that the offsets and the content hold for that version.
#[test]
fn the_arm_tables_are_found_in_both_os_versions() {
    for env in ["NS4_OS_UPDATE_166", "NS4_OS_UPDATE_168"] {
        let Some(code) = update(env) else { continue };
        super::b3_key_taper::B3KeyTaper::from_code(&code).expect(env);
        super::b3_perc_weights::B3PercWeights::from_code(&code).expect(env);
        super::b3_wheel_law::B3WheelLaw::from_code(&code).expect(env);
        super::b3_scanner::ScannerTables::read(&code).expect(env);
        super::b3_key_alloc_tables::KeyAllocTables::read(&code).expect(env);
        super::pipe_steps::PipeSteps::from_code(&code).expect(env);
        super::farfisa_tabs::FarfisaTabTables::from_code(&code).expect(env);
    }
}

/// The Vox type handler's literal pool (`0xC0120F88` case) holds the three depth words.
#[test]
fn the_vox_depth_words_are_literals_of_the_type_handler() {
    let Some(code) = update("NS4_OS_UPDATE_166") else {
        return;
    };
    for (at, depth) in [0x12_0F90, 0x12_0FEC, 0x12_0FE4]
        .into_iter()
        .zip(super::vox_layer::VOX_DEPTHS)
    {
        let word = u32::from_le_bytes(code[at..at + 4].try_into().expect("4 bytes"));
        assert_eq!((word << 8) as f32 / 2_147_483_648.0, depth, "{at:#x}");
    }
}

/// VERIFIED positions of the three weight words of key 60 (ARM key-down, model 2).
#[test]
fn the_farfisa_key_down_addresses_are_those_of_the_arm_capture() {
    let csv = include_str!("../../../../docs/research/data/keydown-organ-models.csv");
    let on: Vec<u32> = csv
        .lines()
        .filter(|l| l.starts_with("organ,2,60,100,on,"))
        .map(|l| {
            let dm = l.rsplit(',').next().expect("dm_word");
            u32::from_str_radix(dm.trim_start_matches("0x"), 16).expect("hex")
        })
        .filter(|&dm| (super::farfisa_fw::WEIGHT_BASE..0xA_0000).contains(&dm))
        .collect();
    let want = super::farfisa_fw::WEIGHT_OFFSETS[..3]
        .iter()
        .map(|off| super::farfisa_fw::WEIGHT_BASE + 60 + off)
        .collect::<Vec<_>>();
    assert_eq!(on, want);
}

/// The smoothing words of the key-down and of a full update, as the ARM sends them.
#[test]
fn the_weight_smoothing_words_are_those_of_the_arm_key_down() {
    let script = include_str!("../../../../docs/research/data/keydown-pipe-c4e4g4.script");
    for bits in [
        super::weights::A_KEY_DOWN_BITS,
        super::weights::A_UPDATE_BITS,
    ] {
        let word = format!("0x{bits:08x}");
        assert!(
            script
                .lines()
                .any(|l| l.split_whitespace().nth(2) == Some(word.as_str())),
            "{word}"
        );
    }
}

/// `0xB2FF0` in the ARM capture of every organ program (`tools/arm_dsp_capture.py`).
#[test]
fn the_second_organ_word_is_in_every_captured_organ_program() {
    let json = include_str!("../../../../docs/research/data/organ_gain_words_by_program.json");
    let words: Vec<&str> = json
        .lines()
        .filter_map(|l| l.trim().strip_prefix("\"0xb2ff0\": "))
        .collect();
    let want = format!(
        "\"0x{:08x}\"",
        super::output_level::ORGAN_SECOND_GAIN_WORD.to_bits()
    );
    assert!(!words.is_empty());
    for w in words {
        assert_eq!(w.trim_end_matches(','), want);
    }
}

/// The crossover literal and the balance menu strings of the v1.66 `bank0_CODE`.
#[test]
fn the_rotary_crossover_and_balance_steps_are_in_the_arm_image() {
    let Some(code) = update("NS4_OS_UPDATE_166") else {
        return;
    };
    let crossover = super::types::ROTARY_CROSSOVER_HZ.to_le_bytes();
    for at in [0x0D_B130, 0x0E_0098] {
        assert_eq!(code[at..at + 4], crossover, "{at:#x}");
    }
    for (i, (bass, horn)) in super::types::ROTARY_BASS_HORN_BALANCES.iter().enumerate() {
        let want = format!("{:.0}/{:.0}\0", bass * 100.0, horn * 100.0);
        let at = 0x2C_20D8 + 8 * i;
        assert_eq!(&code[at..at + want.len()], want.as_bytes(), "step {i}");
    }
}

/// The Pipe bank words of the ARM key-down capture are multiples of `(256 * 127) >> 4 = 2032`,
/// not of `(127 * 127) >> 4 = 1008`.
#[test]
fn the_pipe_bank_words_of_the_arm_capture_carry_the_2032_term() {
    let script = include_str!("../../../../docs/research/data/keydown-pipe-c4e4g4.script");
    let mut seen = 0;
    for line in script.lines() {
        let mut f = line.split_whitespace().skip(1);
        let hex = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok();
        let (Some(dm), Some(bits)) = (f.next().and_then(hex), f.next().and_then(hex)) else {
            continue;
        };
        // `wB = 0x957DE + 0x5C set + wheel`, four sets
        if (0x9_57DE..0x9_594E).contains(&dm) && bits != 0 {
            let units = f64::from(f32::from_bits(bits)) * 8_388_608.0;
            assert_eq!(units % 2032.0, 0.0, "DM {dm:#x}: {units}");
            seen += 1;
        }
    }
    assert!(seen > 0, "the capture holds bank words");
}

fn arm_word(code: &[u8], address: u32) -> u32 {
    let at = (address - 0xC000_0000) as usize;
    u32::from_le_bytes(code[at..at + 4].try_into().expect("4 bytes"))
}

#[test]
fn the_soft_clip_gains_are_literals_of_the_gain_routine() {
    let Some(code) = update("NS4_OS_UPDATE_166") else {
        return;
    };
    let literals = [arm_word(&code, 0xC00B_AC08), arm_word(&code, 0xC00B_AC0C)];
    assert_eq!(literals, super::b3_key_alloc::CLIPPED);
}

#[test]
fn the_percussion_contact_delay_is_the_immediate_of_the_key_down() {
    let Some(code) = update("NS4_OS_UPDATE_166") else {
        return;
    };
    // `mov r3, #imm8` before the call that starts the percussion item
    assert_eq!(
        arm_word(&code, 0xC00C_01E8),
        0xE3A0_3000 | super::b3_key_alloc::PERC_DELAY
    );
}

#[test]
fn the_vox_gain_step_is_the_immediate_of_the_output_stage() {
    let Some(sram) = pno_sram() else { return };
    // a 32 bit immediate is two 16 bit parcels, high first; pc 0x122A3B is byte 0x245476
    let parcel = |at: usize| u32::from(u16::from_le_bytes([sram[at], sram[at + 1]]));
    let immediate = (parcel(0x24_5476) << 16) | parcel(0x24_5478);
    assert_eq!(immediate, (super::vox_output::GAIN_STEP as f32).to_bits());
}

/// Distance of two floats of one sign, in units of the last place.
fn ulps(a: f32, bits: u32) -> u32 {
    a.to_bits().abs_diff(bits)
}

#[test]
fn the_dry_gain_is_within_one_ulp_of_the_arm_edit_capture() {
    let csv = include_str!("../../../../docs/research/data/arm-edit-capture-detail.csv");
    let row = csv
        .lines()
        .find(|l| l.contains("Edt_Org_Preset_kB3PercEnable,1,") && l.contains(",0xb44c0,"))
        .expect("the capture of percussion on");
    let word = row.rsplit(',').next().expect("w2").trim_start_matches("0x");
    let word = u32::from_str_radix(word, 16).expect("hex");
    assert!(ulps(super::percussion_fw_gain::PERC_ON_DRY_GAIN, word) <= 1);
}

#[test]
fn the_smoothing_keep_factor_is_within_one_ulp_of_the_image_words() {
    let Some(sram) = pno_sram() else { return };
    for dm in [0x9_59AD, 0x9_59AE] {
        let word = ldr::dm_word(&sram, dm);
        assert!(
            ulps(super::vibrato_bank::SMOOTH_KEEP, word) <= 1,
            "DM {dm:#x}"
        );
    }
}

#[test]
fn the_vox_output_level_is_within_2e_6_of_the_captured_boot_word() {
    let mut machine = super::b3_bass_fw::Machine::new();
    machine.load_image(B3_INSTALL_DELTA);
    let word = f32::from_bits(machine.rd(0x9_5FD1));
    assert!(
        (super::vox_source::OUTPUT_LEVEL - word).abs() < 2e-6,
        "{word}"
    );
}
