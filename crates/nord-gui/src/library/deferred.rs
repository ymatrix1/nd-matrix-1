//! Program sounds of layers that were off when the program was loaded.
//!
//! A program load decodes only the sounds of layers that are on (in either Layer Scene). Without
//! this, a layer switched on later played whatever the program before had left in it.

use super::BackupLibraryState;
use crate::panel::Stage4PanelState;

impl BackupLibraryState {
    /// The newest load ticket of `slot` (Piano A, B, Synth A, B, C).
    fn slot_ticket(&self, slot: usize) -> u64 {
        match slot {
            0 | 1 => self.piano_ticket[slot],
            _ => self.sample_ticket[slot - 2],
        }
    }

    /// Notes the program's sound of a layer that is off.
    pub(super) fn defer_sound(&self, panel: &mut Stage4PanelState, slot: usize, entry: String) {
        panel.deferred_sounds[slot] = Some((entry, self.slot_ticket(slot)));
    }

    /// Decodes the noted sound of every layer that is now on. A sound loaded into the layer since
    /// (its ticket is newer) wins and drops the note.
    pub(super) fn load_switched_on_sounds(&mut self, panel: &mut Stage4PanelState) {
        let on = [
            panel.piano_a_active,
            panel.piano_b_active,
            panel.synth_a_active,
            panel.synth_b_active,
            panel.synth_c_active,
        ];
        for (slot, on) in on.into_iter().enumerate() {
            if !on {
                continue;
            }
            let Some((entry, ticket)) = panel.deferred_sounds[slot].take() else {
                continue;
            };
            if ticket != self.slot_ticket(slot) {
                continue;
            }
            match slot {
                0 | 1 => self.schedule_piano_entry(&entry, slot == 1, true),
                _ => self.schedule_sample_entry(&entry, slot - 2, true, false),
            }
            self.switched_on_tickets[slot] = self.slot_ticket(slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::support::build_synthetic_zip_stored;
    use super::*;
    use crate::audio::{AudioCommand, AudioHandle};
    use nord_core::cbin::{nord_name_hash, ProgramDecoded};
    use nord_core::piano::NpnoSound;
    use nord_core::synth::{SynthOscMode, SynthSampleSound};
    use std::sync::Arc;

    const PIANO: &str = "Piano/Grand/Test Grand Lrg 6.1.npno";
    const SAMPLE: &str = "Samp Lib/Guitar/Test Guitar_ST Mart 4.1.nsmp4";
    const PROGRAM: &str = "Program/Bank A/Off Layers.ns4p";

    /// A library holding one program whose Piano A and Synth A (Sample mode) are off.
    fn library(tag: &str) -> (BackupLibraryState, std::path::PathBuf) {
        let mut prog = ProgramDecoded::default();
        // Off in both Layer Scenes: the decode keeps only the organ layers on.
        // Organ section only: an enabled section without a layer would play its layer A.
        prog.global.section_enable_i = 0b100;
        prog.global.section_enable_ii = 0b100;
        prog.organ.layer_a_enabled = true;
        prog.piano.enable_ii_mask = 0;
        prog.synth.enable_ii_mask = 0;
        prog.piano.layer_a.enabled = false;
        prog.piano.layer_b.enabled = false;
        prog.piano.layer_a.name_hash = nord_name_hash("Test Grand Lrg 6.1");
        prog.synth.layer_a.enabled = false;
        prog.synth.layer_a.osc_mode = SynthOscMode::Sample;
        prog.synth.layer_a.sample_id = nord_name_hash("Test Guitar_ST Mart 4.1");
        let bytes = prog.to_cbin_file(0, 0).expect("cbin").to_bytes();
        let meta = b"<backup file_version=\"1\" backup_format_version=\"1\" product_id=\"46\"/>";
        let zip = build_synthetic_zip_stored(&[
            ("meta.xml", meta),
            (PROGRAM, &bytes),
            (PIANO, b"cached"),
            (SAMPLE, b"cached"),
        ]);
        let path =
            std::env::temp_dir().join(format!("ns4_deferred_{tag}_{}.ns4b", std::process::id()));
        std::fs::write(&path, zip).expect("write");
        let mut lib = BackupLibraryState::new();
        lib.open_backup_path(&path).expect("open");
        let piano = NpnoSound::new_synthetic("Test Grand", 60, &[0.1], 48_000.0);
        lib.piano_cache.insert(PIANO.into(), Arc::new(piano));
        let sample = SynthSampleSound::new_synthetic("Test Guitar", 60, &[0.1], 48_000.0, None, 0);
        lib.sample_cache.insert(SAMPLE.into(), Arc::new(sample));
        (lib, path)
    }

    fn loads(rx: &crossbeam_channel::Receiver<AudioCommand>) -> (usize, usize) {
        rx.try_iter().fold((0, 0), |(p, s), c| match c {
            AudioCommand::LoadPianoSound { sound: Some(_), .. } => (p + 1, s),
            AudioCommand::LoadSynthSample { sound: Some(_), .. } => (p, s + 1),
            _ => (p, s),
        })
    }

    #[test]
    fn an_off_layer_gets_the_program_sound_when_switched_on() {
        let (mut lib, path) = library("on");
        let (audio, rx) = AudioHandle::new();
        let mut panel = Stage4PanelState::default();
        lib.load_program_entry(PROGRAM, &mut panel, &audio);
        lib.poll_results(&mut panel, &audio);
        assert_eq!(
            loads(&rx),
            (0, 0),
            "nothing decodes for layers that are off"
        );

        panel.piano_a_active = true;
        panel.synth_a_active = true;
        lib.poll_results(&mut panel, &audio);
        assert_eq!(loads(&rx), (1, 1));
        assert_eq!(panel.loaded_piano_name.as_deref(), Some("Test Grand"));

        // Only the first time: off and on again decodes nothing more.
        panel.piano_a_active = false;
        lib.poll_results(&mut panel, &audio);
        panel.piano_a_active = true;
        lib.poll_results(&mut panel, &audio);
        assert_eq!(loads(&rx), (0, 0));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_newer_load_or_program_drops_the_noted_sound() {
        let (mut lib, path) = library("drop");
        let (audio, rx) = AudioHandle::new();
        let mut panel = Stage4PanelState::default();
        lib.load_program_entry(PROGRAM, &mut panel, &audio);
        lib.next_piano_ticket(false); // a piano picked by hand
        panel.apply_program(&ProgramDecoded::default()); // another program
        panel.piano_a_active = true;
        panel.synth_a_active = true;
        lib.poll_results(&mut panel, &audio);
        assert_eq!(loads(&rx), (0, 0));

        lib.load_program_entry(PROGRAM, &mut panel, &audio);
        lib.next_piano_ticket(false);
        panel.piano_a_active = true;
        lib.poll_results(&mut panel, &audio);
        assert_eq!(loads(&rx), (0, 0), "the hand pick wins");
        let _ = std::fs::remove_file(path);
    }
}
