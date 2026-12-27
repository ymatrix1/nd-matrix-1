//! Tests of the String Res choice of the extra voice (`docs/research/piano-string-res.md`).

use super::{test_image, NpnoLevel};
use crate::cbin::Ns4BackupArchive;
use crate::piano::touch_curve::TouchCurve;

fn q23(model: &NpnoLevel, note: u8, velocity: u8, string_res: bool) -> Vec<u32> {
    model
        .voices_string_res(note, velocity, TouchCurve::Medium, string_res)
        .iter()
        .map(|v| v.amplitude_q23)
        .collect()
}

#[test]
fn string_res_off_drops_the_damper_stroke_of_the_extra_voice() {
    // Record 0 normal, record 1 damper-down; class byte of a grand.
    let mut image = test_image(60, &[(0, 0, 127), (1, 600, 127)], 0);
    image[0x44] = 5;
    let model = NpnoLevel::parse(&image).unwrap();
    let records = |on| -> Vec<u16> {
        model
            .voices_string_res(60, 90, TouchCurve::Medium, on)
            .iter()
            .map(|v| v.record)
            .collect()
    };
    assert_eq!(records(true), vec![1, 0]);
    assert_eq!(records(false), vec![0, 0]);
}

/// Factory bank; returns early without `.reference/` or `NS4_FACTORY_BACKUP` (D20).
#[test]
fn string_res_off_matches_the_firmware_levels() {
    let path = std::env::var_os("NS4_FACTORY_BACKUP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
        });
    if !path.is_file() {
        nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
        return;
    }
    let archive = Ns4BackupArchive::open(&path).unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let velvet = "Piano/Grand/Velvet Grand Med 6.1.npno";
    let amber = "Piano/Upright/Amber Upright XL 6.2.npno";
    // (sound, note, ARM level calls with `[core + 0x2C7]` = 1, then = 0), velocity 90.
    let cases: [(&str, u8, [u32; 2], [u32; 2]); 5] = [
        (velvet, 36, [3_567_956, 3_609_414], [4_004_896, 3_609_414]),
        (velvet, 60, [3_178_688, 3_215_622], [3_106_086, 3_215_622]),
        (velvet, 84, [2_864_794, 2_864_794], [3_252_986, 2_864_794]),
        (amber, 60, [2_353_973, 2_353_973], [2_931_755, 2_353_973]),
        (amber, 84, [3_290_784, 3_215_622], [3_651_353, 3_215_622]),
    ];
    for (name, note, on, off) in cases {
        let bytes = archive.read_entry(&mut file, name).unwrap();
        let model = NpnoLevel::parse(&bytes).unwrap();
        assert_eq!(q23(&model, note, 90, true), on, "{name} {note} on");
        assert_eq!(q23(&model, note, 90, false), off, "{name} {note} off");
    }
}
