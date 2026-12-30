//! Single files on synthetic fixtures built in memory.

use super::*;
use crate::audio::{AudioCommand, ProgramEdit};
use crate::library::support::build_synthetic_zip_stored;
use crossbeam_channel::Receiver;
use nord_core::cbin::{
    nord_name_hash, CbinHeader, OrganPresetDecoded, PianoPresetDecoded, ProgramDecoded,
    SynthPresetDecoded,
};

/// A file in a directory of its own, removed on drop, so the file name is exactly `name`.
struct Temp(std::path::PathBuf);

impl Temp {
    fn new(name: &str, bytes: &[u8]) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ndm1-loose-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = self.0.parent().map(std::fs::remove_dir);
    }
}

fn open(
    library: &mut BackupLibraryState,
    name: &str,
    bytes: &[u8],
) -> (Result<Opened, String>, Stage4PanelState, Vec<AudioCommand>) {
    let file = Temp::new(name, bytes);
    let (audio, rx): (_, Receiver<AudioCommand>) = AudioHandle::new();
    let mut panel = Stage4PanelState::default();
    let got = library.open_cbin_file(&file.0, &mut panel, &audio);
    (got, panel, rx.try_iter().collect())
}

fn preset_bytes(preset: SectionPreset) -> Vec<u8> {
    preset.to_file(0, 0, 0).unwrap().to_bytes()
}

fn loaded_program(sent: &[AudioCommand]) -> &ProgramDecoded {
    sent.iter()
        .find_map(|c| match c {
            AudioCommand::LoadProgram(p) => Some(p.as_ref()),
            _ => None,
        })
        .expect("LoadProgram")
}

fn loaded_preset(sent: &[AudioCommand]) -> &SectionPreset {
    sent.iter()
        .find_map(|c| match c {
            AudioCommand::Program(ProgramEdit::LoadPreset {
                preset,
                single: None,
            }) => Some(preset.as_ref()),
            _ => None,
        })
        .expect("LoadPreset of the whole section")
}

#[test]
fn a_program_and_a_live_slot_load_the_same_way() {
    let mut prog = ProgramDecoded::default();
    prog.global.tempo_bpm = 97.0;
    let program = prog.to_cbin_file(0, 0).unwrap().to_bytes();
    let live = prog.to_live_cbin_file(3).unwrap().to_bytes();
    for (name, bytes) in [("My Sound.ns4p", program), ("Live 3.ns4l", live)] {
        let mut library = BackupLibraryState::new();
        // sample tickets are stamps of the same counter
        let before = crate::panel::ui_state::next_order();
        let (got, panel, sent) = open(&mut library, name, &bytes);
        let stem = name.split('.').next().unwrap().to_string();
        assert_eq!(got, Ok(Opened::Program(stem.clone())));
        assert_eq!(loaded_program(&sent).name, stem);
        assert_eq!(loaded_program(&sent).global.tempo_bpm, 97.0);
        assert!(
            before < panel.program_ui.recall_seq,
            "older decodes are dropped"
        );
        assert!(
            library.store_source().template.is_some(),
            "STORE builds on the file"
        );
    }
}

#[test]
fn each_preset_goes_into_its_section_whatever_the_extension_case() {
    let mut organ = OrganPresetDecoded::default();
    organ.drawbars_a = [1, 2, 3, 4, 5, 6, 7, 8, 0];
    let cases = [
        ("O.ns4o", SectionPreset::Organ(Box::new(organ))),
        ("P.NS4N", SectionPreset::Piano(Box::default())),
        ("S.ns4y", SectionPreset::Synth(Box::default())),
    ];
    for (name, preset) in cases {
        let section = preset.section();
        let (got, _panel, sent) = open(&mut BackupLibraryState::new(), name, &preset_bytes(preset));
        let stem = name.split('.').next().unwrap().to_string();
        assert_eq!(got, Ok(Opened::Preset(section, stem)));
        assert_eq!(loaded_preset(&sent).section(), section);
        assert!(
            !sent
                .iter()
                .any(|c| matches!(c, AudioCommand::LoadProgram(_))),
            "the other sections stay"
        );
    }
}

#[test]
fn a_loose_preset_finds_its_piano_in_the_open_bank() {
    let entry = "Piano/Grand/Astoria Grand Lrg 6.1.npno";
    let bank = Temp::new(
        "bank.ns4b",
        &build_synthetic_zip_stored(&[(entry, b"npno")]),
    );
    let mut library = BackupLibraryState::new();
    library.open_backup_path(&bank.0).unwrap();
    let mut piano = PianoPresetDecoded::default();
    piano.layer_a.enabled = true;
    piano.layer_a.name_hash = nord_name_hash("Astoria Grand Lrg 6.1");
    let bytes = preset_bytes(SectionPreset::Piano(Box::new(piano)));
    let (got, _panel, _sent) = open(&mut library, "Grand.ns4n", &bytes);
    assert!(got.is_ok());
    assert!(library.notices.is_empty(), "{:?}", library.notices);
    assert!(library.pending_jobs > 0, "the piano is being loaded");
}

#[test]
fn a_loose_preset_without_a_bank_says_the_sound_is_missing() {
    let mut piano = PianoPresetDecoded::default();
    piano.layer_a.enabled = true;
    let mut library = BackupLibraryState::new();
    let bytes = preset_bytes(SectionPreset::Piano(Box::new(piano)));
    assert!(open(&mut library, "P.ns4n", &bytes).0.is_ok());
    assert_eq!(library.notices, [crate::panel::FwMessage::PianoNotFound]);
}

#[test]
fn a_synth_preset_supersedes_a_sample_decode_requested_before_it() {
    let mut library = BackupLibraryState::new();
    let before = library.sample_ticket;
    let bytes = preset_bytes(SectionPreset::Synth(Box::<SynthPresetDecoded>::default()));
    assert!(open(&mut library, "S.ns4y", &bytes).0.is_ok());
    assert!(library
        .sample_ticket
        .iter()
        .zip(before)
        .all(|(a, b)| *a > b));
}

/// A `.ns4t` of the size and schema `CbinFile::parse` requires; the payload is zero.
fn settings_bytes() -> Vec<u8> {
    CbinFile {
        header: CbinHeader {
            format_version: 1,
            kind: CbinKind::Settings,
            bank_index: 0,
            location_index: 0,
            category_id: 0,
            schema_id: 0x006C,
            schema_le: 0x006C,
            checksum: 0,
            reserved: [0; 18],
        },
        payload: {
            let mut payload = vec![0; 76];
            payload[0] = 0x42;
            payload
        },
    }
    .to_bytes()
}

#[test]
fn a_settings_file_sets_the_menus_and_sends_them() {
    let (got, panel, sent) = open(
        &mut BackupLibraryState::new(),
        "Settings.ns4t",
        &settings_bytes(),
    );
    assert_eq!(got, Ok(Opened::Settings));
    // every system, sound and output item of the file is sent as a menu edit
    assert_eq!(sent.len(), 24);
    assert!(panel.program_ui.menu.chosen("system.2.transpose"));
}

#[test]
fn a_damaged_file_is_refused_and_changes_nothing() {
    let short = &settings_bytes()[..60];
    for (name, bytes) in [
        ("x.ns4p", &b"not a CBIN"[..]),
        ("x.ns4t", short),
        ("x.ns4o", b""),
    ] {
        let (got, _panel, sent) = open(&mut BackupLibraryState::new(), name, bytes);
        assert!(got.unwrap_err().starts_with(name), "{name}");
        assert!(sent.is_empty(), "{name}");
    }
}
