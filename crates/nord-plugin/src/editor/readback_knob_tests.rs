//! A knob drag survives the round trip through its host parameter.

use super::index::ParamIndex;
use super::readback_modern::sync_modern_from_params;
use crate::params::Stage4Params;
use nord_core::cbin::{ENV_ATTACK_MS_TABLE, ENV_DECAY_MS_TABLE, ENV_RELEASE_MS_TABLE};
use nord_gui::modern_ui::ModernUiState;
use nord_gui::panel::Stage4PanelState;

/// A slow drag moves one step a frame: the knob writes the step's time and the next frame reads it
/// back. The tables repeat times, so the read-back must not return to the first step of a pair.
#[test]
fn a_slow_drag_crosses_repeated_envelope_times() {
    let stages = [
        ("syntht_filter_env_attack_1", &ENV_ATTACK_MS_TABLE),
        ("syntht_filter_env_decay_1", &ENV_DECAY_MS_TABLE),
        ("syntht_filter_env_release_1", &ENV_RELEASE_MS_TABLE),
    ];
    let params = Stage4Params::default();
    let mut s = Stage4PanelState::default();
    for (stage, (id, table)) in stages.into_iter().enumerate() {
        let index = ParamIndex::new(&params);
        let mut modern = ModernUiState::new(true);
        for step in (0..128u8).chain((0..127).rev()) {
            modern.synth_filter.env_knobs[stage] = step;
            index.note_written(id, table[usize::from(step)] / 1000.0);
            sync_modern_from_params(&index, &mut modern, &mut s);
            assert_eq!(modern.synth_filter.env_knobs[stage], step, "{id}");
        }
    }
}
