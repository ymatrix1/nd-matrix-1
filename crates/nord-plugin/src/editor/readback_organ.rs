//! Read-back of the Organ B preset and percussion and of the Rotary buttons, so a project load or
//! host automation shows on the Modern UI and the next click starts from it.

use super::index::ParamIndex;
use nord_core::organ::clamp_stop_angle;
use nord_gui::audio::{ANGLE_NARROW_DEG, ANGLE_WIDE_DEG};
use nord_gui::modern_ui::ModernUiState;
use nord_gui::panel::Stage4PanelState;

pub(crate) const DRAWBARS_B: [&str; 9] = [
    "drawbar_b_1_16",
    "drawbar_b_2_5_1_3",
    "drawbar_b_3_8",
    "drawbar_b_4_4",
    "drawbar_b_5_2_2_3",
    "drawbar_b_6_2",
    "drawbar_b_7_1_3_5",
    "drawbar_b_8_1_1_3",
    "drawbar_b_9_1",
];

/// Copies the host values into the UI state.
pub(super) fn sync_organ_from_params(
    idx: &ParamIndex,
    modern: &mut ModernUiState,
    s: &mut Stage4PanelState,
) {
    let b = &mut modern.organ_view_b;
    for (slot, id) in b.drawbars.iter_mut().zip(DRAWBARS_B) {
        if let Some(v) = idx.shown(id) {
            *slot = v.round().clamp(0.0, 8.0) as u8;
        }
    }
    for (flag, id) in [
        (&mut b.perc_on, "organ_b_perc_enable"),
        (&mut b.perc_soft, "organ_b_perc_soft"),
        (&mut b.perc_fast, "organ_b_perc_fast"),
        (&mut b.perc_third, "organ_b_perc_third"),
        (&mut s.organ_ui.rotary_organ, "organy_rotary_on_1"),
    ] {
        if let Some(v) = idx.shown(id) {
            *flag = v >= 0.5;
        }
    }
    if let Some(v) = idx.shown("organy_stop_angle_1") {
        s.organ_ui.rotary_stop_angle = clamp_stop_angle(v.round() as u8);
    }
    if let Some(v) = idx.shown("organy_mic_angle_1") {
        s.organ_ui.rotary_angle_wide = v > (ANGLE_WIDE_DEG + ANGLE_NARROW_DEG) / 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Stage4Params;
    use std::sync::Arc;

    #[test]
    fn host_values_reach_the_organ_b_view_and_the_rotary_buttons() {
        let idx = ParamIndex::new(&Arc::new(Stage4Params::default()));
        for (id, v) in [
            ("drawbar_b_1_16", 2.0),
            ("organ_b_perc_soft", 1.0),
            ("organy_rotary_on_1", 0.0),
            ("organy_stop_angle_1", 4.0),
            ("organy_mic_angle_1", ANGLE_NARROW_DEG),
        ] {
            idx.note_written(id, v);
        }
        let mut modern = ModernUiState::new(true);
        let mut s = Stage4PanelState::default();
        sync_organ_from_params(&idx, &mut modern, &mut s);
        assert_eq!(modern.organ_view_b.drawbars[0], 2);
        assert!(modern.organ_view_b.perc_soft);
        assert!(!s.organ_ui.rotary_organ && !s.organ_ui.rotary_angle_wide);
        assert_eq!(s.organ_ui.rotary_stop_angle, 4);
    }
}
