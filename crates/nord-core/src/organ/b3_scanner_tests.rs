use super::*;
use crate::organ::b3_bass_fw::{
    real_bank0, real_image, synthetic_image, BassImage, Machine, B3_INSTALL_DELTA,
};
use crate::organ::ToneWheelSource;

/// VERIFIED: per vibrato type, fnv1a64 of the two output words over 2,000 `sharc-chain` calls;
/// written by `tools/organ_b3_scanner.py golden`, our measured oracle output (D20).
const GOLDEN: &str = include_str!("../../../../docs/research/data/b3-fw-scanner-golden.csv");

#[test]
fn each_type_sends_its_depth_taps_and_its_vibrato_or_chorus_sections() {
    let tables = ScannerTables::synthetic();
    for kind in 0..6u8 {
        let words = tables.words(kind);
        let word = |a: u32| words.iter().find(|w| w.0 == a).unwrap().1;
        let depth = u32::from(kind / 2) + 1;
        assert_eq!(word(TAPS + 8), 24 + depth);
        let chorus = kind % 2 == 1;
        assert_eq!(word(DRY_GAIN) != 0, chorus);
        // `b0` of section 0 of the made up tables: 0.5 in chorus, 1 in vibrato
        let b0 = if chorus { 0.5f32 } else { 1.0 };
        assert_eq!(word(BLOCK - 18), b0.to_bits());
    }
    let mut addresses: Vec<u32> = tables.words(5).iter().map(|w| w.0).collect();
    addresses.sort_unstable();
    addresses.dedup();
    assert_eq!(addresses.len(), TYPE_WORDS);
    assert_eq!(tables.words(9), tables.words(5));
}

#[test]
fn the_program_modes_are_the_six_types_in_the_order_of_the_arm() {
    use ScannerMode::{Off, C1, C2, C3, V1, V2, V3};
    let ids: Vec<_> = [V1, C1, V2, C2, V3, C3].map(type_of).to_vec();
    assert_eq!(ids, (0..6).map(Some).collect::<Vec<_>>());
    assert_eq!(type_of(Off), None);
}

/// The type ids against the words of the OS file: a chorus mode sends a dry gain, a vibrato mode
/// none, `Vn` and `Cn` share their taps and the tap swing grows with `n`. Needs the OS update file.
#[test]
fn the_program_modes_pick_the_words_of_their_name_from_the_os_file() {
    use ScannerMode::{C1, C2, C3, V1, V2, V3};
    let Some(image) = real_image() else { return };
    let words = |mode| image.scanner.words(type_of(mode).unwrap());
    let word = |mode, a: u32| words(mode).iter().find(|w| w.0 == a).unwrap().1;
    let taps = |mode| -> Vec<u32> { (0..9).map(|i| word(mode, TAPS + i)).collect() };
    let swing = |mode| {
        let t = taps(mode);
        t.iter().max().unwrap() - t.iter().min().unwrap()
    };
    for (v, c) in [(V1, C1), (V2, C2), (V3, C3)] {
        assert_eq!(word(v, DRY_GAIN), 0, "{v:?}");
        assert_ne!(word(c, DRY_GAIN), 0, "{c:?}");
        assert_eq!(taps(v), taps(c), "{v:?}");
    }
    assert!(swing(V1) < swing(V2) && swing(V2) < swing(V3));
}

/// The switch word: the ARM's vibrato handler loads the Q23 value `0x7FFFFF` and the address
/// `0xB44AE` for its int sender (literals of v1.66, `+0x100` in v1.68). Needs the OS update file.
#[test]
fn the_switch_word_is_the_handlers_literal() {
    let Some(code) = real_bank0() else { return };
    let word = |at: usize| u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
    let shift = if word(0x12_0FB8) == ENABLE { 0 } else { 0x100 };
    assert_eq!(word(0x12_0FB8 + shift), ENABLE);
    assert_eq!(q23_bits(word(0x12_0F6C + shift)), ENABLE_ON);
}

/// The hinted offset of the table is where the block lies (`+0x368` in v1.68). Needs the OS
/// update file.
#[test]
fn the_table_lies_at_its_hinted_offset() {
    let Some(code) = real_bank0() else { return };
    let at = resolve_hashed(&code, &[LOCATE]).unwrap()[0];
    assert!([0, 0x368].contains(&(at - LOCATE.0 as usize)), "{at:x}");
}

#[test]
fn the_stage_writes_the_type_and_shuts_the_crossfade_when_off() {
    let mut stage = B3BassStage::new_b3(&synthetic_image());
    let word = |s: &B3BassStage, a: u32| s.machine().rd(a);
    stage.set_scanner(Some(1));
    assert_eq!(word(&stage, ENABLE), ENABLE_ON);
    assert_eq!(word(&stage, DRY_GAIN), 0x3F33_3332);
    stage.set_scanner(Some(4));
    assert_eq!((word(&stage, DRY_GAIN), word(&stage, TAPS + 8)), (0, 27));
    stage.set_scanner(None);
    assert_eq!(word(&stage, ENABLE), 0);
}

#[test]
fn the_switch_is_off_by_default_and_needs_the_stage() {
    let mut o = OrganLayer::new(48_000.0);
    assert!(!o.b3_scanner_on());
    o.set_b3_scanner(true);
    assert!(o.b3_scanner_on() && !o.b3_scanner_replaces());
    o.tonewheel_source = ToneWheelSource::B3Wheels;
    o.set_b3_processor_with(true, Some(&synthetic_image()));
    assert!(o.b3_scanner_replaces());
    let mut new = OrganLayer::new(48_000.0);
    new.swap_engine_owned(&mut o);
    assert!(new.b3_scanner_on(), "the choice stays with the engine");
}

fn fnv(words: impl Iterator<Item = u32>) -> u64 {
    words
        .flat_map(u32::to_le_bytes)
        .fold(0xCBF2_9CE4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3)
        })
}

/// The oracle (`sharc-chain`) runs the same chord with the words of each type: 2,000 calls of
/// output per type, hashed (`tools/organ_b3_scanner.py golden`). Both the interpreter and the
/// native equations, which the stage runs, must give them. Needs the OS update file.
#[test]
fn the_scanner_types_are_bit_exact_against_the_oracle_golden() {
    let Some(image) = real_image() else { return };
    let mut seen = 0;
    for line in GOLDEN.lines().filter(|l| !l.starts_with('#')) {
        let (name, hex) = line.split_once(',').unwrap();
        let want = u64::from_str_radix(hex.trim_start_matches("0x"), 16).unwrap();
        for native in [false, true] {
            let mut m = Machine::new();
            m.load_image(&image.csv);
            m.load_image(B3_INSTALL_DELTA);
            crate::organ::b3_fw_chord_words::load_chord(&mut m, &image.keys);
            m.set_programs(Some(&image.gen), &image.b3);
            if native {
                m.enable_native();
            }
            assert_eq!(m.native_parts(), (native, native), "generator, processor");
            if let Ok(kind) = name.parse::<u8>() {
                for (address, bits) in image.scanner.words(kind) {
                    m.wr(address, bits);
                }
                m.wr(UNMUTE, 1.0f32.to_bits());
                m.wr(ENABLE, ENABLE_ON);
            }
            let got = fnv((0..2_000).flat_map(|_| m.step().map(f32::to_bits)));
            assert_eq!(got, want, "type {name}, native {native}");
        }
        seen += 1;
    }
    assert_eq!(seen, 7);
}

/// The processor multiplies the switch and the mute word: with either at zero the settled output
/// is that of the other at zero, and differs from the output with both set. Needs the OS update
/// file.
#[test]
fn the_crossfade_is_the_product_of_the_switch_and_mute_words() {
    let Some(image) = real_image() else { return };
    let run = |enable: u32, unmute: u32| {
        let mut m = Machine::new();
        m.load_image(&image.csv);
        m.load_image(B3_INSTALL_DELTA);
        crate::organ::b3_fw_chord_words::load_chord(&mut m, &image.keys);
        m.set_programs(Some(&image.gen), &image.b3);
        for (address, bits) in image.scanner.words(1) {
            m.wr(address, bits);
        }
        m.wr(ENABLE, enable);
        m.wr(UNMUTE, unmute);
        let out: Vec<f32> = (0..6_000).flat_map(|_| m.step()).collect();
        out[8_000..].to_vec()
    };
    let one = 1.0f32.to_bits();
    let on = run(ENABLE_ON, one);
    let worst = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .fold(0.0f32, |w, (x, y)| w.max((x - y).abs()))
    };
    let (muted, off) = (run(ENABLE_ON, 0), run(0, one));
    assert!(
        worst(&muted, &off) < 1e-3 * worst(&on, &off),
        "{}",
        worst(&muted, &off)
    );
    assert!(worst(&on, &off) > 1e-3);
}

/// A held A4 (8 ft only) on the engine path: instantaneous frequency per 20 ms.
fn pitch_track(image: &BassImage, mode: ScannerMode, scanner: bool) -> (Vec<f32>, Vec<f32>) {
    let mut o = OrganLayer::new(48_000.0);
    o.tonewheel_source = ToneWheelSource::B3Wheels;
    o.set_b3_processor_with(true, Some(image));
    o.set_b3_scanner(scanner);
    o.scanner_mode = mode;
    o.rotary_enabled = false;
    o.key_click_enabled = false;
    o.drawbars = [0, 0, 8, 0, 0, 0, 0, 0, 0];
    o.note_on(69);
    let x: Vec<f32> = (0..48_000).map(|_| o.render_frame()[0]).collect();
    let track = x[24_000..]
        .chunks(960)
        .map(|c| {
            let up: Vec<f32> = (1..c.len())
                .filter(|&i| c[i - 1] <= 0.0 && c[i] > 0.0)
                .map(|i| i as f32 - c[i] / (c[i] - c[i - 1]))
                .collect();
            (up.len() - 1) as f32 * 48_000.0 / (up[up.len() - 1] - up[0])
        })
        .collect();
    (x, track)
}

/// Vibrato off the switch changes nothing; with a type it replaces the native model and the
/// pitch swings wider with the depth. Needs the OS update file.
#[test]
fn the_stage_scanner_follows_the_program_type() {
    let Some(image) = real_image() else { return };
    let off = pitch_track(&image, ScannerMode::Off, false).0;
    assert_eq!(pitch_track(&image, ScannerMode::Off, true).0, off);
    let swing = |mode| {
        let t = pitch_track(&image, mode, true).1;
        let max = t.iter().copied().fold(f32::MIN, f32::max);
        let min = t.iter().copied().fold(f32::MAX, f32::min);
        max - min
    };
    let (v1, v2, v3) = (
        swing(ScannerMode::V1),
        swing(ScannerMode::V2),
        swing(ScannerMode::V3),
    );
    println!("swing Hz: V1 {v1} V2 {v2} V3 {v3}");
    assert!(v1 > 1.0 && v2 > 1.3 * v1 && v3 > 1.2 * v2, "{v1} {v2} {v3}");
    assert_ne!(
        pitch_track(&image, ScannerMode::C3, true).0,
        pitch_track(&image, ScannerMode::C3, false).0
    );
}
