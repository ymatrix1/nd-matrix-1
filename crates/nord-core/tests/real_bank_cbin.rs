//! Real-data checks of the `CBIN` header and preset claims against the factory backup.
//!
//! Needs the factory backup (`Nord Stage 4 Factory Restore RevK v1.66.ns4b`, vendor data, never
//! committed, D20 / D128) in `.reference/`, or the path in `NS4_FACTORY_BACKUP`. Without it the
//! test prints `skipped` and returns, so CI stays green.

use nord_core::cbin::program_flags::REVERB_BIT;
use nord_core::cbin::{
    live_entry_name, CbinFile, CbinKind, Ns4BackupArchive, PresetSection, ProgramDecoded,
    SectionPreset,
};
use nord_core::engine::default_layer_a;
use nord_core::engine::LiveSlots;
use nord_core::piano::VelocityTouch;
use std::collections::{BTreeMap, BTreeSet};
use std::io::BufReader;
use std::path::PathBuf;

const BACKUP_NAME: &str = "Nord Stage 4 Factory Restore RevK v1.66.ns4b";

fn backup_path() -> Option<PathBuf> {
    let p = std::env::var_os("NS4_FACTORY_BACKUP")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference")
                .join(BACKUP_NAME)
        });
    p.is_file().then_some(p)
}

#[test]
fn factory_headers_checksums_and_preset_blocks_are_as_documented() {
    let Some(path) = backup_path() else {
        nord_testskip::skip("factory backup not found in .reference/ or NS4_FACTORY_BACKUP");
        return;
    };
    let archive = Ns4BackupArchive::open(&path).expect("open backup");
    let mut file = BufReader::new(std::fs::File::open(&path).unwrap());
    let mut read = |ext: &str| -> Vec<(String, CbinFile)> {
        archive
            .entries_with_ext(ext)
            .iter()
            .map(|e| {
                let bytes = archive.read_entry(&mut file, &e.name).expect("read entry");
                let cbin = CbinFile::parse(&bytes).expect("CBIN");
                assert!(cbin.checksum_ok(), "{}: checksum", e.name);
                (e.name.clone(), cbin)
            })
            .collect()
    };

    // 384 programs: banks A..F (0..=5) full, G and H empty.
    let programs = read(".ns4p");
    let slots: BTreeSet<(u16, u16)> = programs
        .iter()
        .map(|(_, f)| (f.header.bank_index, f.header.location_index))
        .collect();
    let full: BTreeSet<(u16, u16)> = (0..6).flat_map(|b| (0..64).map(move |l| (b, l))).collect();
    assert_eq!((programs.len(), &slots), (384, &full));
    for (name, f) in &programs {
        // only the codes `0..=10` are stored as KB zones (`cbin/kb_zone.rs`)
        let prog = ProgramDecoded::from_cbin_file(f).expect("decode");
        assert!(prog.global.kb_zone.iter().all(|&c| c <= 10), "{name}");
        // the three section blocks a preset file repeats
        assert_eq!(
            [f.payload[45], f.payload[180], f.payload[327]],
            [0x11, 0x0C, 0x1E],
            "{name}"
        );
    }

    // Live slots: bank 0, location = slot, the archive names we generate.
    let live = read(".ns4l");
    assert_eq!(live.len(), 8);
    let mut slots = LiveSlots::default();
    for (name, f) in &live {
        assert_eq!(f.header.bank_index, 0, "{name}");
        let slot = slots.import_live_file(f, 48_000.0).expect("import");
        assert_eq!(slot, usize::from(f.header.location_index), "{name}");
        assert_eq!(name, &live_entry_name(f.header.location_index));
    }

    assert_eq!(read(".ns4t").len(), 1);

    // Presets: count per bank, unique locations, folder by bank, block bytes unchanged by a
    // decode and pack.
    for (ext, section, len, tag, banks) in [
        (".ns4o", PresetSection::Organ, 135, 0x11u8, vec![64usize]),
        (".ns4n", PresetSection::Piano, 147, 0x0C, vec![64, 32]),
        (".ns4y", PresetSection::Synth, 493, 0x1E, vec![64; 6]),
    ] {
        let mut per_bank = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (name, f) in read(ext) {
            let (bank, loc) = (f.header.bank_index, f.header.location_index);
            assert!(loc < 64 && seen.insert((bank, loc)), "{name}");
            assert!(
                name.starts_with(&format!("{}/Bank {}/", section.folder(), bank + 1)),
                "{name}"
            );
            *per_bank.entry(bank).or_insert(0usize) += 1;
            assert!(matches!(
                f.header.kind,
                CbinKind::OrganPreset | CbinKind::PianoPreset | CbinKind::SynthPreset
            ));
            assert_eq!((f.payload.len(), f.payload[0]), (len, tag), "{name}");
            let preset = SectionPreset::from_file(&f).expect("decode");
            assert_eq!(preset.pack().expect("pack"), f.payload, "{name}");
        }
        assert_eq!(per_bank.into_values().collect::<Vec<_>>(), banks, "{ext}");
    }
}

/// The committed ARM recall runs (`tools/synth_knob_words.py`, `tools/synth_res_recall.py`): the
/// cutoff and resonance knobs the decoder reads are the values the firmware holds.
#[test]
fn decoded_cutoff_and_resonance_knobs_equal_the_arm_recall() {
    let Some(path) = backup_path() else {
        nord_testskip::skip("factory backup not found in .reference/ or NS4_FACTORY_BACKUP");
        return;
    };
    let archive = Ns4BackupArchive::open(&path).expect("open backup");
    let mut file = BufReader::new(std::fs::File::open(&path).unwrap());
    let mut programs = BTreeMap::new();
    for e in archive.entries_with_ext(".ns4p") {
        let stem = e.name.rsplit('/').next().unwrap();
        let bytes = archive.read_entry(&mut file, &e.name).expect("read entry");
        let cbin = CbinFile::parse(&bytes).expect("CBIN");
        let prog = ProgramDecoded::from_cbin_file(&cbin).expect("decode");
        programs.insert(stem.trim_end_matches(".ns4p").to_string(), prog);
    }
    let layer = |program: &str, i: &str| {
        let synth = &programs[program].synth;
        [&synth.layer_a, &synth.layer_b, &synth.layer_c][i.parse::<usize>().unwrap()].clone()
    };

    let cutoff = include_str!("../../../docs/research/data/synth-knob-words-recall.csv");
    let mut rows = 0;
    for line in cutoff.lines().skip(1) {
        let c: Vec<&str> = line.split(',').collect();
        let cell: u8 = c[11].parse().unwrap();
        assert_eq!(layer(c[0], c[1]).filter_cutoff_knob, Some(cell), "{line}");
        rows += 1;
    }
    assert_eq!(rows, 225);

    let res = include_str!("../../../docs/research/data/synth-res-recall.csv");
    let mut rows = 0;
    for line in res.lines().skip(1) {
        let c: Vec<&str> = line.split(',').collect();
        let recalled: f32 = c[3].parse().unwrap();
        let ours = layer(c[0], c[1]).filter_resonance * 127.0;
        assert!((ours - recalled).abs() < 1e-3, "{line}: {ours}");
        rows += 1;
    }
    assert_eq!(rows, 111);
}

/// The committed firmware recalls (`tools/arm_program_globals.py`, `arm_program_perf.py`,
/// `arm_program_touch_bits.py`) against the decoder, per factory program.
#[test]
fn decoded_switches_equal_the_arm_recall() {
    let Some(path) = backup_path() else {
        nord_testskip::skip("factory backup not found in .reference/ or NS4_FACTORY_BACKUP");
        return;
    };
    let archive = Ns4BackupArchive::open(&path).expect("open backup");
    let mut file = BufReader::new(std::fs::File::open(&path).unwrap());
    let raw: BTreeMap<String, Vec<u8>> = archive
        .entries_with_ext(".ns4p")
        .into_iter()
        .map(|e| {
            let bytes = archive.read_entry(&mut file, &e.name).expect("read entry");
            let cbin = CbinFile::parse(&bytes).expect("CBIN");
            (e.name.clone(), cbin.payload)
        })
        .collect();
    let decoded = |name: &str| {
        let bytes = archive
            .read_entry(
                &mut BufReader::new(std::fs::File::open(&path).unwrap()),
                name,
            )
            .expect(name);
        ProgramDecoded::from_cbin_file(&CbinFile::parse(&bytes).expect(name)).expect(name)
    };
    let programs = |json: &str| {
        let v: serde_json::Value = serde_json::from_str(json).expect("json");
        v["programs"].as_object().expect("programs").clone()
    };
    let ints = |v: &serde_json::Value| -> Vec<u64> {
        v.as_array()
            .expect("array")
            .iter()
            .map(|x| x.as_u64().expect("int"))
            .collect()
    };
    let flags = |b: &[bool]| -> Vec<u64> { b.iter().map(|&x| u64::from(x)).collect() };

    let globals = programs(include_str!(
        "../../../docs/research/data/program-globals-recall.json"
    ));
    for (name, want) in &globals {
        let prog = decoded(name);
        let got = prog.global.global_fx.reverb;
        // the flag is the payload bit the constant names
        let bytes = &raw[name.as_str()];
        assert_eq!(
            bytes[REVERB_BIT / 8] & (0x80 >> (REVERB_BIT % 8)) != 0,
            got,
            "{name}"
        );
        assert_eq!(vec![u64::from(got)], ints(&want["rvb_global"]), "{name}");
    }
    assert_eq!(globals.len(), 122);

    let perf = programs(include_str!(
        "../../../docs/research/data/program-performance-recall.json"
    ));
    for (name, want) in &perf {
        let p = decoded(name).global.performance;
        assert_eq!(flags(&[p.kb_hold]), ints(&want["kb_hold"]), "{name}");
        assert_eq!(
            flags(&[p.organ_pstick]),
            ints(&want["organ_pstick"]),
            "{name}"
        );
        assert_eq!(
            flags(&p.piano_pstick),
            ints(&want["piano_pstick"]),
            "{name}"
        );
        assert_eq!(
            flags(&p.synth_pstick),
            ints(&want["synth_pstick"]),
            "{name}"
        );
        assert_eq!(
            flags(&p.synth_hold_layer),
            ints(&want["synth_hold_layer"]),
            "{name}"
        );
        let range: Vec<u64> = p.synth_range_index.iter().map(|&x| x.into()).collect();
        assert_eq!(range, ints(&want["synth_range"]), "{name}");
    }
    assert_eq!(perf.len(), 94);

    let touch = programs(include_str!(
        "../../../docs/research/data/piano-touch-recall.json"
    ));
    let value = |t: VelocityTouch| match t {
        VelocityTouch::Heavy => 0u64,
        VelocityTouch::Medium => 1,
        VelocityTouch::Light => 2,
    };
    for (name, want) in &touch {
        let piano = decoded(name).piano;
        assert_eq!(
            [value(piano.layer_a.touch), value(piano.layer_b.touch)],
            [want["A"].as_u64().unwrap(), want["B"].as_u64().unwrap()],
            "{name}"
        );
    }
    assert!(touch.len() > 300, "{}", touch.len());
}

/// Zone enable bytes read from the booted ARM (`tools/arm_program_routing.py`, OS v1.66) for
/// four factory programs: `(program, scene I, scene II)`, bit `i` = layer `i`.
#[test]
fn scene_masks_equal_the_arm_zone_bytes() {
    let Some(path) = backup_path() else {
        nord_testskip::skip("factory backup not found in .reference/ or NS4_FACTORY_BACKUP");
        return;
    };
    let archive = Ns4BackupArchive::open(&path).expect("open backup");
    let mut file = BufReader::new(std::fs::File::open(&path).unwrap());
    for (stem, one, two) in [
        ("B3 Chords n Solo", 0x03u8, 0),
        ("Horizon Whl", 0x74, 0x70),
        ("Sidechain Whl II", 0x14, 0x60),
        ("Tines Layer", 0x30, 0),
    ] {
        let suffix = format!("/{stem}.ns4p");
        let entry = archive
            .entries_with_ext(".ns4p")
            .into_iter()
            .find(|e| e.name.ends_with(&suffix))
            .expect(stem);
        let bytes = archive.read_entry(&mut file, &entry.name).expect(stem);
        let g = ProgramDecoded::from_cbin_file(&CbinFile::parse(&bytes).expect(stem))
            .expect(stem)
            .global;
        assert_eq!([g.scene_1_mask, g.scene_2_mask], [one, two], "{stem}");
        if stem == "Tines Layer" {
            // `tools/arm_program_load.py`: the firmware's own load gives piano view mask 1 for
            // the stored mask 0, so zone bytes read `[0, 0, 1, 0, 1, 1, 0]`.
            assert_eq!(default_layer_a(g.section_enable_i, g.scene_1_mask), 0x34);
        }
    }
}

/// The ARM's morph cells of `FM Harpies` layer A (`tools/arm_program_morph.py --cells`, OS
/// v1.66): `kArpRange` reads `[7, 22, 0, 0]`, base then wheel, aftertouch and pedal steps.
#[test]
fn fm_harpies_arp_range_morph_equals_the_arm_cells() {
    let Some(path) = backup_path() else {
        nord_testskip::skip("factory backup not found in .reference/ or NS4_FACTORY_BACKUP");
        return;
    };
    let archive = Ns4BackupArchive::open(&path).expect("open backup");
    let mut file = BufReader::new(std::fs::File::open(&path).unwrap());
    let entry = archive
        .entries_with_ext(".ns4p")
        .into_iter()
        .find(|e| e.name.ends_with("/FM Harpies.ns4p"))
        .expect("FM Harpies");
    let bytes = archive.read_entry(&mut file, &entry.name).expect("read");
    let layer = ProgramDecoded::from_cbin_file(&CbinFile::parse(&bytes).expect("CBIN"))
        .expect("decode")
        .synth
        .layer_a;
    let m = layer.arp_range_morph;
    let steps = [m.wheel, m.aftertouch, m.ctrl_pedal].map(|x| (x * 127.0).round() as i32);
    assert_eq!((layer.arp.range, steps), (7, [22, 0, 0]));
}
