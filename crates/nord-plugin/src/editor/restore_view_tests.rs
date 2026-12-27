//! Issue #1779: a reopened project played its sound while the editor showed the defaults.

use super::draw::EditorState;
use super::index::ParamIndex;
use super::library_sync;
use super::notes::note_queue;
use super::write::{ParamWrite, ParamWriter};
use crate::library_off_tests::{block, initialize};
use crate::loader::LoadJob;
use crate::NdMatrix1Plugin;
use nih_plug::prelude::*;
use nih_plug_egui::{egui, EguiState};
use nord_core::cbin::{
    nord_name_hash, stored_archive, CbinFile, PianoPresetDecoded, ProgramDecoded, SectionPreset,
};
use std::sync::Arc;

fn program() -> Box<ProgramDecoded> {
    let mut prog = ProgramDecoded::default();
    prog.organ.layer_a_level = 0.3;
    prog.organ.drawbars_a = [1, 2, 3, 4, 5, 6, 7, 8, 0];
    prog.organ.fx.amp_enabled = true;
    prog.organ.fx.eq_bass_db = 6.0;
    prog.synth.layer_a.enabled = true;
    prog.synth.layer_a.filter_cutoff_hz = 900.0;
    prog.piano.layer_a.enabled = true;
    prog.piano.layer_a.level = 0.45;
    prog.piano.layer_a.name_hash = nord_name_hash("Test Grand");
    // Through a file, as the library opens programs.
    let bytes = prog.to_cbin_file(0, 0).unwrap().to_bytes();
    let mut filed = CbinFile::parse(&bytes).unwrap().decode_program().unwrap();
    filed.name = "DarkFloydWah".into();
    Box::new(filed)
}

fn plugin() -> NdMatrix1Plugin {
    NdMatrix1Plugin {
        library_source: crate::auto_library::LibrarySource::None,
        ..Default::default()
    }
}

/// The editor as `create_with_meter` builds it, before the host restores anything.
fn editor(p: &NdMatrix1Plugin) -> EditorState {
    let index = Arc::new(ParamIndex::new(p.params.as_ref()).with_program_hold(p.params.clone()));
    let (notes, rx) = note_queue(64);
    std::mem::forget(rx);
    EditorState::with_library(index, notes, p.load_tx.clone(), Default::default(), None)
}

/// A backup holding the two pianos the sounds of these tests name.
fn backup(tag: &str) -> std::path::PathBuf {
    let meta: &[u8] = b"<backup file_version=\"1\" backup_format_version=\"1\" product_id=\"46\"/>";
    let zip = stored_archive(&[
        ("meta.xml", meta),
        ("Piano/Grand/Test Grand.npno", b"x"),
        ("Piano/Upright/Test Upright.npno", b"y"),
    ])
    .expect("archive");
    let name = format!("ns4_restore_{tag}_{}.ns4b", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, zip).expect("write");
    path
}

fn piano_preset(name: &str) -> LoadJob {
    let mut p = PianoPresetDecoded::default();
    p.layer_a.enabled = true;
    p.layer_b.enabled = false;
    p.layer_a.name_hash = nord_name_hash(name);
    LoadJob::Preset {
        preset: Box::new(SectionPreset::Piano(Box::new(p))),
        single: None,
    }
}

/// Counts the parameter writes of a frame.
struct Writes<'a>(&'a mut usize);

impl ParamWriter for Writes<'_> {
    fn write(&mut self, _write: &ParamWrite) -> bool {
        *self.0 += 1;
        true
    }
}

/// One frame of the window; returns how many parameters the editor wrote.
fn frame(ctx: &egui::Context, st: &mut EditorState, p: &NdMatrix1Plugin) -> usize {
    let mut writes = 0;
    let egui_state = EguiState::from_size(1280, 820);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        library_sync::frame(ctx, &egui_state, st, &p.params, Writes(&mut writes));
    });
    writes
}

#[test]
fn a_reopened_project_shows_the_sound_it_plays() {
    let mut a = plugin();
    initialize(&mut a);
    a.load_tx.push(LoadJob::Program(program())).unwrap();
    block(&mut a);
    let blob = a.params.serialize_fields();

    let mut b = plugin();
    let mut st = editor(&b);
    let ctx = egui::Context::default();
    frame(&ctx, &mut st, &b);
    b.params.deserialize_fields(&blob);
    initialize(&mut b);
    block(&mut b);
    let mut writes = 0;
    for _ in 0..3 {
        writes += frame(&ctx, &mut st, &b);
        block(&mut b);
    }
    assert_eq!(st.panel.prog_title, "DarkFloydWah");
    assert_eq!(st.panel.organ_drawbars, [1, 2, 3, 4, 5, 6, 7, 8, 0]);
    assert!((st.panel.organ_a_level - 0.3).abs() < 0.01);
    assert!((st.panel.fx_ui.chains[0].bass - 6.0).abs() < 0.3);
    assert!((st.panel.synth_cutoff - 900.0).abs() < 30.0);
    assert!((st.panel.piano_a_level - 0.45).abs() < 0.01);
    assert_eq!(
        writes, 0,
        "showing a sound must not write the host's values"
    );
    assert_eq!(
        a.params.library_state.sound(),
        b.params.library_state.sound(),
        "nor change what the project saves"
    );

    // A window opened again later shows it too.
    let mut reopened = editor(&b);
    frame(&egui::Context::default(), &mut reopened, &b);
    assert_eq!(reopened.panel.prog_title, "DarkFloydWah");
}

/// Sound names: a preset over the program wins after a reopen, and a later load by the panel does
/// not put the recorded names back over what the panel shows.
#[test]
fn a_reopened_project_names_the_presets_sound() {
    let path = backup("names");
    let mut a = plugin();
    initialize(&mut a);
    a.load_tx.push(LoadJob::Program(program())).unwrap();
    a.load_tx.push(piano_preset("Test Upright")).unwrap();
    block(&mut a);
    let blob = a.params.serialize_fields();

    let mut b = plugin();
    let mut st = editor(&b);
    st.library.open_backup_path(&path).expect("open");
    let ctx = egui::Context::default();
    frame(&ctx, &mut st, &b);
    b.params.deserialize_fields(&blob);
    initialize(&mut b);
    block(&mut b);
    frame(&ctx, &mut st, &b);
    assert_eq!(st.panel.loaded_piano_name.as_deref(), Some("Test Upright"));

    // The panel names its own loads (a merged bank's entry is not recorded in the project).
    st.panel.loaded_piano_name = Some("Merged Piano".into());
    let organ = SectionPreset::init(nord_core::cbin::PresetSection::Organ);
    let job = LoadJob::Preset {
        preset: Box::new(organ),
        single: None,
    };
    b.load_tx.push(job).unwrap();
    block(&mut b);
    frame(&ctx, &mut st, &b);
    let _ = std::fs::remove_file(&path);
    assert_eq!(st.panel.loaded_piano_name.as_deref(), Some("Merged Piano"));
}
