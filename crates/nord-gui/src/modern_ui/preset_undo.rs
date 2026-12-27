//! UNDO right after a Preset Library load: the engine swaps the old layers back, so the layer B / C
//! views, Synth A's arp pattern and the sound names go back with it.

use super::arp_pattern::ArpPattern;
use super::layer_views::{OrganView, PianoView};
use super::state::ModernUiState;
use super::synth_view::SynthView;
use crate::panel::Stage4PanelState;

/// The layer B / C views as they were before the last preset was mirrored into them.
#[derive(Debug, Clone, Copy)]
pub struct ViewsBefore {
    organ: OrganView,
    piano: PianoView,
    /// Layer A: the values a preset load writes outside the panel's preset fields.
    piano_a: (bool, u8, u8, i8),
    synth_a: SynthView,
    synth: [SynthView; 2],
    arp_pattern: ArpPattern,
}

impl ModernUiState {
    pub(super) fn keep_views(&mut self, state: &Stage4PanelState) {
        self.views_before_preset = Some(ViewsBefore {
            organ: self.organ_view_b,
            piano: self.piano_view_b,
            piano_a: (
                self.piano_soft_rel,
                self.piano_dyn_comp,
                self.piano_unison,
                state.piano_octave,
            ),
            synth_a: SynthView::from_state(state, self),
            synth: self.synth_view,
            arp_pattern: self.arp_pattern,
        });
    }

    /// Call before sending UNDO, with the handle's `edit_count`. Does nothing unless the preset
    /// load is still the last edit, which is the one UNDO (a single level) reverts.
    pub fn undo_preset_views(&mut self, state: &mut Stage4PanelState, edits: u32) {
        self.undo_layer_views(state, edits);
        if !state.undo_preset_names(edits) {
            return;
        }
        if let Some(before) = self.views_before_preset.take() {
            self.organ_view_b = before.organ;
            self.piano_view_b = before.piano;
            (
                self.piano_soft_rel,
                self.piano_dyn_comp,
                self.piano_unison,
                state.piano_octave,
            ) = before.piano_a;
            before.synth_a.store(state, self);
            self.synth_view = before.synth;
            self.arp_pattern = before.arp_pattern;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::{OrganPresetDecoded, SectionPreset};
    use nord_core::organ::OrganModel;

    #[test]
    fn undo_restores_b_views_and_names_only_while_the_load_is_the_last_edit() {
        let mut state = Stage4PanelState {
            loaded_piano_b_name: Some("Old".into()),
            ..Default::default()
        };
        let mut modern = ModernUiState::new(true);
        let mut o = OrganPresetDecoded::default();
        o.model_b = OrganModel::Vox;
        let preset = SectionPreset::Organ(Box::new(o));
        let before = modern.organ_view_b.model;
        for (undo_at, expected) in [(9, OrganModel::Vox), (5, before)] {
            state.apply_section_preset(&preset, None);
            state.seal_preset_undo(5);
            modern.organ_view_b.model = before;
            modern.synth_view[0].tabs.arp_run = false;
            modern.sync_program(&mut state);
            state.loaded_piano_b_name = Some("New".into());
            modern.synth_view[0].tabs.arp_run = true;
            modern.undo_preset_views(&mut state, undo_at);
            assert_eq!(modern.organ_view_b.model, expected);
            assert_eq!(modern.synth_view[0].tabs.arp_run, undo_at != 5);
        }
        assert_eq!(
            state.piano_name(1),
            Some("New"),
            "the name before the second load"
        );
    }
}
