//! The piano and sample names of a sound that was loaded past this library (the plugin's own
//! loader decodes a restored project's banks).

use super::{short_name, BackupLibraryState};
use crate::panel::Stage4PanelState;
use nord_core::cbin::{ProgramDecoded, ProgramSoundRefs, SectionPreset};

/// Library entries of Piano A, B and Synth A, B, C.
pub type SoundKeys = [Option<String>; 5];

fn keys(refs: ProgramSoundRefs) -> SoundKeys {
    [
        refs.piano_a,
        refs.piano_b,
        refs.synth_a,
        refs.synth_b,
        refs.synth_c,
    ]
}

impl BackupLibraryState {
    /// The entries `program` names, as far as the open banks hold them.
    pub fn program_sound_keys(&self, program: &ProgramDecoded) -> SoundKeys {
        keys(self.resolve_refs(0, |a| a.resolve_program_sounds(program)))
    }

    /// The entries `preset` names, in the order of the banks (layer A of the file first).
    pub fn preset_sound_keys(&self, preset: &SectionPreset) -> SoundKeys {
        keys(self.resolve_refs(0, |a| preset.resolve_sounds(a)))
    }

    /// Shows the names of `sounds` on the panel. Without an open library nothing is changed.
    pub fn name_sounds(&self, panel: &mut Stage4PanelState, sounds: SoundKeys) {
        if !self.is_open() {
            return;
        }
        let mut names = sounds
            .into_iter()
            .map(|entry| entry.map(|e| short_name(&e).to_string()));
        let mut next = || names.next().flatten();
        panel.loaded_piano_name = next();
        panel.loaded_piano_b_name = next();
        panel.loaded_sample_name = next();
        panel.loaded_sample_bc_names = [next(), next()];
    }
}

#[cfg(test)]
mod tests {
    use super::super::support::build_synthetic_zip_stored;
    use super::*;
    use nord_core::cbin::nord_name_hash;

    #[test]
    fn the_entries_of_a_program_are_shown_by_name() {
        let meta = b"<backup file_version=\"1\" backup_format_version=\"1\" product_id=\"46\"/>";
        let zip = build_synthetic_zip_stored(&[
            ("meta.xml", meta),
            ("Piano/Grand/Test Grand.npno", b"x"),
        ]);
        let path = std::env::temp_dir().join(format!("ns4_names_{}.ns4b", std::process::id()));
        std::fs::write(&path, zip).expect("write");
        let mut lib = BackupLibraryState::new();
        let mut panel = Stage4PanelState::default();
        let mut program = ProgramDecoded::default();
        program.piano.layer_a.name_hash = nord_name_hash("Test Grand");
        lib.name_sounds(&mut panel, lib.program_sound_keys(&program));
        assert_eq!(panel.loaded_piano_name, None, "no library, no names");

        lib.open_backup_path(&path).expect("open");
        let mut sounds = lib.program_sound_keys(&program);
        sounds[1] = Some("Piano/Upright/Picked.npno".into());
        lib.name_sounds(&mut panel, sounds);
        let _ = std::fs::remove_file(&path);
        assert_eq!(panel.loaded_piano_name.as_deref(), Some("Test Grand"));
        assert_eq!(panel.loaded_piano_b_name.as_deref(), Some("Picked"));
        assert_eq!(panel.loaded_sample_name, None);
    }
}
