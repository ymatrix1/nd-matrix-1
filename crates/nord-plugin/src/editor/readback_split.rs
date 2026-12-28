//! Read-back of the keyboard split: the footer zone rail and the Split chip draw the panel's
//! `program_ui.split`, so it follows the parameters `core_sync::sync_layers_and_splits` applies
//! to the engine.

use super::index::ParamIndex;
use nord_core::morph::CrossfadeWidth;
use nord_gui::panel::Stage4PanelState;

/// The split switch, keys and crossfades the engine takes from the host. A parameter a loaded
/// program still holds (`shown` is `None`) keeps the program's value, as in the engine.
pub(super) fn sync_split(idx: &ParamIndex, s: &mut Stage4PanelState) {
    let split = &mut s.program_ui.split;
    if let Some(v) = idx.shown("split_enabled") {
        let on = v >= 0.5;
        s.split_active = on;
        split.on = on;
        // The one host switch turns all three points on. While it is off the point flags stay,
        // so the chip keeps naming the same keys.
        if on {
            split.enabled = [true; 3];
        }
    }
    for i in 0..3 {
        if let Some(v) = idx.shown(&format!("split_{}_note", i + 1)) {
            split.notes[i] = v.round() as u8;
        }
        if let Some(v) = idx.shown(&format!("split_{}_crossfade", i + 1)) {
            split.xfade[i] = match v.round() as i32 {
                1 => CrossfadeWidth::Small,
                2 => CrossfadeWidth::Large,
                _ => CrossfadeWidth::Off,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Stage4Params;
    use crate::program_hold::{Gate, Group};
    use nih_plug::prelude::{BoolParam, IntParam, IntRange};
    use nord_core::engine::Stage4Engine;
    use std::sync::Arc;

    fn host() -> Arc<Stage4Params> {
        let int = |v| IntParam::new("t", v, IntRange::Linear { min: 0, max: 127 });
        let p = Arc::new(Stage4Params {
            split_enabled: BoolParam::new("t", true),
            split_1_note: int(48),
            split_2_note: int(60),
            split_3_note: int(84),
            split_2_crossfade: int(1),
            split_3_crossfade: int(2),
            ..Stage4Params::default()
        });
        p.program_hold.bind(&p);
        p
    }

    #[test]
    fn the_panel_shows_the_split_the_engine_plays() {
        let p = host();
        let idx = ParamIndex::new(&*p).with_program_hold(Arc::clone(&p));
        let mut s = Stage4PanelState::default();
        sync_split(&idx, &mut s);

        let mut engine = Stage4Engine::new(48_000.0);
        p.sync_layers_and_splits(&mut engine, Gate::OPEN);
        let split = &s.program_ui.split;
        assert!(s.split_active && split.on);
        for (i, point) in engine.split_router.splits.iter().enumerate() {
            assert_eq!(split.enabled[i], point.enabled, "point {i}");
            assert_eq!(split.notes[i], point.midi_note, "point {i}");
            assert_eq!(split.xfade[i], point.crossfade, "point {i}");
        }
        assert_eq!(split.notes, [48, 60, 84]);
    }

    #[test]
    fn a_held_program_keeps_its_points_until_the_host_moves_them() {
        let p = host();
        let idx = ParamIndex::new(&*p).with_program_hold(Arc::clone(&p));
        let mut s = Stage4PanelState::default();
        s.program_ui.split.notes = [41, 65, 89];
        p.program_hold.hold(Group::PROGRAM);

        sync_split(&idx, &mut s);
        assert!(!s.split_active);
        assert_eq!(s.program_ui.split.notes, [41, 65, 89]);
        assert_eq!(s.program_ui.split.enabled, [false, true, false]);

        idx.arm("split_2_note");
        sync_split(&idx, &mut s);
        assert_eq!(s.program_ui.split.notes, [41, 60, 89]);
    }
}
