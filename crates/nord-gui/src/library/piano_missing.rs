//! Which Piano layers ask for a model the library does not hold, and of which type, so that the
//! bay can flash that TYPE LED (manual p.24).

use super::BackupLibraryState;
use nord_core::cbin::{PianoLayerDecoded, ProgramSoundRefs, SectionPreset};
use nord_core::morph::LayerId;
use nord_core::piano::PianoCategory;

/// Kept for a switched-off layer too: the bay flashes it once the layer is on.
fn missing(layer: &PianoLayerDecoded, entry: &Option<String>) -> Option<PianoCategory> {
    entry.is_none().then_some(layer.category)
}

impl BackupLibraryState {
    /// A program load replaces both layers.
    pub(super) fn note_program_pianos(
        &mut self,
        a: &PianoLayerDecoded,
        b: &PianoLayerDecoded,
        refs: &ProgramSoundRefs,
    ) {
        self.set_missing_piano(false, missing(a, &refs.piano_a));
        self.set_missing_piano(true, missing(b, &refs.piano_b));
    }

    /// A missing model has no decode of its own to supersede an earlier one still running, which
    /// would clear the warning and play the older sound: its ticket is retired here.
    fn set_missing_piano(&mut self, slot_b: bool, missing: Option<PianoCategory>) {
        if missing.is_some() {
            self.next_piano_ticket(slot_b);
        }
        self.piano_missing[usize::from(slot_b)] = missing;
    }

    /// A Piano preset load touches the layers it loads: one with `single` (layer A of the file,
    /// onto that layer), else both.
    pub(super) fn note_preset_pianos(
        &mut self,
        preset: &SectionPreset,
        single: Option<LayerId>,
        refs: &ProgramSoundRefs,
    ) {
        let SectionPreset::Piano(p) = preset else {
            return;
        };
        match single {
            Some(id) => {
                self.set_missing_piano(id == LayerId::PianoB, missing(&p.layer_a, &refs.piano_a));
            }
            None => self.note_program_pianos(&p.layer_a, &p.layer_b, refs),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::PresetSection;

    fn layer(enabled: bool, category: PianoCategory) -> PianoLayerDecoded {
        PianoLayerDecoded {
            enabled,
            category,
            ..Default::default()
        }
    }

    #[test]
    fn layers_without_an_entry_are_missing_whether_on_or_off() {
        let mut lib = BackupLibraryState::new();
        let refs = ProgramSoundRefs {
            piano_b: Some("Piano/Upright/u.npno".into()),
            ..Default::default()
        };
        let a = layer(true, PianoCategory::Clav);
        let b = layer(true, PianoCategory::Upright);
        lib.note_program_pianos(&a, &b, &refs);
        assert_eq!(lib.piano_missing, [Some(PianoCategory::Clav), None]);
        lib.note_program_pianos(&layer(false, PianoCategory::Clav), &b, &refs);
        assert_eq!(lib.piano_missing, [Some(PianoCategory::Clav), None]);
    }

    #[test]
    fn a_missing_model_retires_the_decode_still_running_for_its_layer_only() {
        use crate::audio::AudioHandle;
        use crate::panel::Stage4PanelState;
        let mut lib = BackupLibraryState::new();
        let sound = nord_core::piano::NpnoSound::new_synthetic("Older", 60, &[0.1], 48_000.0);
        lib.cache_piano_for_test("Piano/Grand/Older.npno", std::sync::Arc::new(sound));
        let mut panel = Stage4PanelState::default();
        let (audio, _rx) = AudioHandle::new();
        // the older load is queued and not yet polled
        lib.request_piano_entry("Piano/Grand/Older.npno");
        let b = lib.piano_ticket[1];
        let mut preset = SectionPreset::init(PresetSection::Piano);
        let SectionPreset::Piano(p) = &mut preset else {
            panic!("a Piano preset");
        };
        p.layer_a = layer(false, PianoCategory::Digital);
        lib.note_preset_pianos(&preset, Some(LayerId::PianoA), &ProgramSoundRefs::default());
        assert_eq!(lib.piano_ticket[1], b, "the other layer keeps its load");
        lib.poll_results(&mut panel, &audio);
        assert_eq!(panel.piano_name(0), None);
        assert_eq!(lib.piano_missing, [Some(PianoCategory::Digital), None]);
    }

    #[test]
    fn picking_another_model_replaces_the_missing_piano() {
        use crate::audio::AudioHandle;
        use crate::panel::Stage4PanelState;
        let mut lib = BackupLibraryState::new();
        lib.piano_missing = [Some(PianoCategory::Grand), Some(PianoCategory::Clav)];
        let sound = nord_core::piano::NpnoSound::new_synthetic("Other", 60, &[0.1], 48_000.0);
        lib.cache_piano_for_test("Piano/Grand/Other.npno", std::sync::Arc::new(sound));
        let mut panel = Stage4PanelState::default();
        let (audio, _rx) = AudioHandle::new();
        lib.request_piano_entry("Piano/Grand/Other.npno");
        lib.poll_results(&mut panel, &audio);
        assert_eq!(panel.piano_name(0), Some("Other"));
        assert_eq!(lib.piano_missing, [None, Some(PianoCategory::Clav)]);
    }

    #[test]
    fn a_single_layer_preset_leaves_the_other_layer() {
        let mut lib = BackupLibraryState::new();
        lib.piano_missing = [Some(PianoCategory::Grand), None];
        let mut preset = SectionPreset::init(PresetSection::Piano);
        let SectionPreset::Piano(p) = &mut preset else {
            panic!("a Piano preset");
        };
        p.layer_a = layer(true, PianoCategory::Digital);
        lib.note_preset_pianos(&preset, Some(LayerId::PianoB), &ProgramSoundRefs::default());
        assert_eq!(
            lib.piano_missing,
            [Some(PianoCategory::Grand), Some(PianoCategory::Digital)]
        );
    }
}
