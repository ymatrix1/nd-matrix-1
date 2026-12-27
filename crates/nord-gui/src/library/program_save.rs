//! STORE to a `.ns4p` file: the program being played, patched onto the file it was loaded from.
//!
//! Spec: `docs/specs/cbin-and-presets.md` section 5.8. The template keeps every header byte and
//! payload bit the engine does not map, so an unedited program is written back bit identical.

use super::BackupLibraryState;
use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::panel::Stage4PanelState;
use nord_core::cbin::{nord_name_hash, CbinFile, ProgramDecoded};
use nord_core::engine::ProgramState;
use std::path::Path;

/// Sounds the user put in the layers since the program was loaded: Piano A, B, Synth A, B, C.
pub type SoundPicks = [Option<String>; 5];

/// What a STORE builds on: the file the program came from and the sounds picked since.
#[derive(Debug, Clone, Default)]
pub struct StoreSource {
    pub template: Option<CbinFile>,
    pub picks: SoundPicks,
    /// SOLO is on: the layer on / off switches stay as the base program has them (manual p.42,
    /// Solo is not part of a program).
    pub solo: bool,
}

/// `true` when both decode to the same program; the name is not part of the file.
fn same_program(a: &ProgramDecoded, b: &ProgramDecoded) -> bool {
    a.global == b.global && a.organ == b.organ && a.piano == b.piano && a.synth == b.synth
}

fn stem(entry: &str) -> Option<&str> {
    Path::new(entry).file_stem().and_then(|s| s.to_str())
}

/// Puts every layer on / off switch of both Layer Scenes back to what `base` stores.
fn keep_layer_switches(prog: &mut ProgramDecoded, base: &ProgramDecoded) {
    let (g, b) = (&mut prog.global, &base.global);
    g.section_enable_i = b.section_enable_i;
    g.section_enable_ii = b.section_enable_ii;
    g.scene_1_mask = b.scene_1_mask;
    g.scene_2_mask = b.scene_2_mask;
    prog.organ.layer_a_enabled = base.organ.layer_a_enabled;
    prog.organ.layer_b_enabled = base.organ.layer_b_enabled;
    prog.organ.enable_ii_mask = base.organ.enable_ii_mask;
    prog.piano.layer_a.enabled = base.piano.layer_a.enabled;
    prog.piano.layer_b.enabled = base.piano.layer_b.enabled;
    prog.piano.enable_ii_mask = base.piano.enable_ii_mask;
    prog.synth.layer_a.enabled = base.synth.layer_a.enabled;
    prog.synth.layer_b.enabled = base.synth.layer_b.enabled;
    prog.synth.layer_c.enabled = base.synth.layer_c.enabled;
    prog.synth.enable_ii_mask = base.synth.enable_ii_mask;
}

/// The `.ns4p` of `state`. `loaded` is the program the panel last loaded; the source's template is
/// used only while it is still that program (another load path may have replaced it).
pub fn build_program_file(
    state: &ProgramState,
    source: &StoreSource,
    loaded: Option<&ProgramDecoded>,
) -> Result<CbinFile, String> {
    let template = source.template.as_ref().and_then(|file| {
        let prog = ProgramDecoded::from_cbin_file(file).ok()?;
        loaded
            .is_none_or(|l| same_program(&prog, l))
            .then_some((file, prog))
    });
    let mut prog = match (&template, loaded) {
        (Some((_, prog)), _) => prog.clone(),
        (None, Some(loaded)) => loaded.clone(),
        (None, None) => ProgramDecoded::default(),
    };
    let base = source.solo.then(|| prog.clone());
    state.export_into(&mut prog);
    if let Some(base) = &base {
        keep_layer_switches(&mut prog, base);
    }
    let [piano_a, piano_b, synth @ ..] = &source.picks;
    for (pick, layer) in [
        (piano_a, &mut prog.piano.layer_a),
        (piano_b, &mut prog.piano.layer_b),
    ] {
        if let Some(name) = pick.as_deref().and_then(stem) {
            layer.name_hash = nord_name_hash(name);
        }
    }
    let layers = [
        &mut prog.synth.layer_a,
        &mut prog.synth.layer_b,
        &mut prog.synth.layer_c,
    ];
    for (i, (pick, layer)) in synth.iter().zip(layers).enumerate() {
        if let Some(name) = pick.as_deref().and_then(stem) {
            if state.synth_plays_sample(i) {
                layer.osc_mode = nord_core::synth::SynthOscMode::Sample;
                layer.sample_id = nord_name_hash(name);
            }
        }
    }
    match &template {
        Some((file, _)) => prog.to_cbin_file_like(file),
        None => prog.to_cbin_file(prog.bank_index, prog.location_index),
    }
    .map_err(|e| e.to_string())
}

impl BackupLibraryState {
    /// The file a program was just loaded from; the sounds picked before belong to the last one.
    pub(super) fn note_program_file(&mut self, file: CbinFile) {
        self.store_source = StoreSource {
            template: Some(file),
            ..Default::default()
        };
    }

    /// A sound the user (not a program load) put into layer `slot` of [`SoundPicks`].
    pub(super) fn note_sound_pick(&mut self, slot: usize, entry: &str) {
        if let Some(pick) = self.store_source.picks.get_mut(slot) {
            *pick = Some(entry.to_string());
        }
    }

    /// What a STORE taken now builds on.
    pub fn store_source(&self) -> StoreSource {
        self.store_source.clone()
    }

    /// Loads a stored `.ns4p` from disk, with the sounds of the open bank.
    pub fn load_stored_program(
        &mut self,
        path: &Path,
        name: &str,
        panel: &mut Stage4PanelState,
        audio: &AudioHandle,
    ) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file = CbinFile::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut prog = file
            .decode_program()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        prog.name = name.to_string();
        // The stored file holds the whole transpose: a panel one on top would double it.
        panel.program_ui.transp = Default::default();
        audio.send_command(AudioCommand::Program(ProgramEdit::Transpose(0)));
        self.invalidate_pending_sounds();
        self.apply_loaded_program(0, name, prog, panel, audio);
        self.note_program_file(file);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::engine::Stage4Engine;

    fn loaded() -> (CbinFile, ProgramDecoded, Stage4Engine) {
        let mut file = ProgramDecoded::default().to_cbin_file(2, 5).unwrap();
        file.header.reserved = [9; 18];
        let prog = ProgramDecoded::from_cbin_file(&file).unwrap();
        let mut engine = Stage4Engine::new(48_000.0);
        engine.apply_program(&prog);
        (file, prog, engine)
    }

    #[test]
    fn an_unedited_program_is_stored_bit_for_bit() {
        let (file, prog, engine) = loaded();
        let source = StoreSource {
            template: Some(file.clone()),
            ..Default::default()
        };
        let out = build_program_file(&engine.capture_state(), &source, Some(&prog)).unwrap();
        assert_eq!(out.to_bytes(), file.to_bytes());
    }

    #[test]
    fn picked_pianos_and_edits_are_stored_and_the_header_kept() {
        let (file, prog, mut engine) = loaded();
        engine.piano_a.unison = 3;
        engine.scene.scene_1_mask = 0b0000_0100;
        let mut source = StoreSource {
            template: Some(file),
            ..Default::default()
        };
        source.picks[0] = Some("Piano/Grand/Astoria Grand Lrg 6.1.npno".into());
        let out = build_program_file(&engine.capture_state(), &source, Some(&prog)).unwrap();
        assert_eq!(out.header.reserved, [9; 18]);
        let back = out.decode_program().unwrap();
        assert_eq!(back.piano.layer_a.name_hash, 0x444e_bb81);
        assert_eq!(back.piano.layer_a.unison, 3);
        assert_eq!(back.global.scene_1_mask, 0b0000_0100);
    }

    #[test]
    fn solo_is_not_stored() {
        let (file, prog, mut engine) = loaded();
        engine.scene.scene_1_mask = 0b0000_0001;
        engine.scene.scene_2_mask = 0b0000_0001;
        engine.piano_a.unison = 2;
        let source = StoreSource {
            template: Some(file),
            solo: true,
            ..Default::default()
        };
        let out = build_program_file(&engine.capture_state(), &source, Some(&prog)).unwrap();
        let back = out.decode_program().unwrap();
        assert_eq!(back.global.scene_1_mask, prog.global.scene_1_mask);
        assert_eq!(back.global.scene_2_mask, prog.global.scene_2_mask);
        assert_eq!(back.piano.layer_a.unison, 2, "sound edits are stored");
    }

    #[test]
    fn a_stale_template_is_not_used() {
        let (file, mut prog, engine) = loaded();
        prog.global.tempo_bpm = 90.0;
        let source = StoreSource {
            template: Some(file),
            ..Default::default()
        };
        let out = build_program_file(&engine.capture_state(), &source, Some(&prog)).unwrap();
        assert_eq!(out.header.reserved, [0; 18]);
    }

    #[test]
    fn a_stored_file_loads_and_becomes_the_next_template() {
        let (file, _, _) = loaded();
        let dir = std::env::temp_dir().join(format!("ndm1-store-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Mine.ns4p");
        std::fs::write(&path, file.to_bytes()).unwrap();
        let mut library = BackupLibraryState::new();
        let mut panel = Stage4PanelState::default();
        let (audio, rx) = AudioHandle::new();
        library
            .load_stored_program(&path, "Mine", &mut panel, &audio)
            .unwrap();
        assert_eq!(library.store_source().template, Some(file));
        assert_eq!(panel.prog_title, "Mine");
        assert!(rx
            .try_iter()
            .any(|c| matches!(c, AudioCommand::LoadProgram(_))));
        assert!(library
            .load_stored_program(&dir.join("none.ns4p"), "x", &mut panel, &audio)
            .is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
