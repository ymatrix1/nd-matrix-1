//! A single CBIN file opened from disk (drop or file dialog), outside any library: a program
//! (`.ns4p`), a Live slot (`.ns4l`), a section preset (`.ns4o` / `.ns4n` / `.ns4y`) or the
//! settings file (`.ns4t`).
//!
//! The header tag decides, not the file extension. Piano and sample names resolve against the
//! open banks, as for an entry of a backup.

use super::settings_file::apply_settings;
use super::BackupLibraryState;
use crate::audio::AudioHandle;
use crate::panel::Stage4PanelState;
use nord_core::cbin::{CbinFile, CbinKind, PresetSection, SectionPreset, SettingsDecoded};
use std::path::Path;

/// What opening a single file did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// A `.ns4p` or `.ns4l` is now the running program.
    Program(String),
    /// A preset went into its section of the running program.
    Preset(PresetSection, String),
    /// A `.ns4t`: its system, sound and output settings are applied.
    Settings,
}

impl BackupLibraryState {
    /// Reads, checks and applies the CBIN file at `path`.
    pub fn open_cbin_file(
        &mut self,
        path: &Path,
        panel: &mut Stage4PanelState,
        audio: &AudioHandle,
    ) -> Result<Opened, String> {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let fail = |e: &dyn std::fmt::Display| format!("{file_name}: {e}");
        let bytes = std::fs::read(path).map_err(|e| fail(&e))?;
        let file = CbinFile::parse(&bytes).map_err(|e| fail(&e))?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        match file.header.kind {
            CbinKind::Program | CbinKind::Live => {
                let mut prog = file.decode_program().map_err(|e| fail(&e))?;
                if !name.is_empty() {
                    prog.name = name.clone();
                }
                let name = prog.name.clone();
                // A decode requested before this file must not land after the program.
                panel.program_ui.recall_seq = crate::panel::ui_state::next_order();
                self.invalidate_pending_sounds();
                self.apply_loaded_program(0, file_name, prog, panel, audio);
                self.note_program_file(file);
                Ok(Opened::Program(name))
            }
            CbinKind::OrganPreset | CbinKind::PianoPreset | CbinKind::SynthPreset => {
                let preset = SectionPreset::from_file(&file).map_err(|e| fail(&e))?;
                if preset.section() == PresetSection::Synth {
                    self.invalidate_sample_presets();
                }
                self.apply_preset(&preset, preset.clone(), None, 0, &name, panel, audio);
                Ok(Opened::Preset(preset.section(), name))
            }
            CbinKind::Settings => {
                let settings = SettingsDecoded::from_cbin_file(&file).map_err(|e| fail(&e))?;
                apply_settings(&mut panel.program_ui.menu, audio, &settings)
                    .map_err(|e| fail(&e))?;
                Ok(Opened::Settings)
            }
            CbinKind::PianoSample | CbinKind::SampleLibrary => Err(fail(
                &"a piano or sample file needs its own extension (.npno, .nsmp4)",
            )),
        }
    }
}

#[cfg(test)]
#[path = "loose_file_tests.rs"]
mod more_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_reported_by_name() {
        let (audio, _rx) = AudioHandle::new();
        let mut panel = Stage4PanelState::default();
        let mut library = BackupLibraryState::new();
        let err = library
            .open_cbin_file(Path::new("/nonexistent/Gone.ns4y"), &mut panel, &audio)
            .unwrap_err();
        assert!(err.starts_with("Gone.ns4y: "), "{err}");
    }
}
