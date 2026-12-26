//! The piano layer side: the switch, the timbre to mode map and what stays with the engine.

use super::{TimbreFilterTable, CLAV_CLASS, CLAV_MODES};
use crate::cbin::piano_preset::{timbre_bits, timbre_of_raw};
use crate::piano::timbre_gain::{mode_for_class, raw_of};
use crate::piano::{PianoLayer, PianoTimbre};
use std::sync::Arc;

impl PianoLayer {
    /// Switches the firmware timbre (`--firmware-piano-timbre`): the per-note gain tables of the
    /// generic and Electric modes and, when a table is installed ([`super::attach`]), the timbre filter. Reads
    /// nothing, so a host may call it on the audio thread.
    pub fn set_firmware_piano_timbre(&mut self, on: bool) {
        if on != self.firmware_timbre_gain {
            self.firmware_timbre_gain = on;
            // the states of the last time it ran are stale
            self.timbre_filter.built_for = None;
        }
    }

    /// Selects a timbre from a panel or host control. A change replaces the stored rocker value
    /// ([`PianoLayer::timbre_rocker`]) with the canonical one, so returning to the old timbre does
    /// not bring a program's rocker value back, in the sound or in an export.
    pub fn set_timbre(&mut self, timbre: PianoTimbre) {
        if timbre != self.timbre {
            self.timbre = timbre;
            self.timbre_rocker = Some(timbre_bits(timbre, None) as u8);
        }
    }

    /// Sets the Clav pick-up EQ rocker (manual p.26), a sum of
    /// [`CLAV_SOFT`](super::CLAV_SOFT), `CLAV_TREBLE` and `CLAV_BRILLIANT`. The timbre follows as
    /// a program load derives it from the stored value.
    pub fn set_timbre_rocker(&mut self, rocker: u8) {
        self.timbre = timbre_of_raw(rocker & 7);
        self.timbre_rocker = Some(rocker & 7);
    }

    /// Keeps the filter table with the engine when `other`, the layer this one replaces, is
    /// swapped out: a state captured by another engine may have none. The filter states stay with
    /// their layer and restart only if it next plays through another table, so a swap and swap
    /// back restores them. Moves the `Arc`s only (no allocation, no drop), so the audio thread may
    /// call it.
    pub(crate) fn swap_engine_owned(&mut self, other: &mut PianoLayer) {
        std::mem::swap(
            &mut self.timbre_filter.table,
            &mut other.timbre_filter.table,
        );
    }

    /// The installed filter table.
    #[cfg(test)]
    pub(crate) fn timbre_filter_table(&self) -> Option<Arc<TimbreFilterTable>> {
        self.timbre_filter.table.clone()
    }

    /// Installs a timbre filter table (`None` removes it).
    pub fn set_timbre_filter_table(&mut self, table: Option<Arc<TimbreFilterTable>>) {
        self.timbre_filter.set_table(table);
    }

    /// The firmware timbre mode whose filter plays on this layer, `None` when the opt-in is off,
    /// there is no table or the mode has no row.
    ///
    /// The Clav class takes its mode from the stored rocker value ([`CLAV_MODES`]); the other
    /// classes use [`mode_for_class`], the same map as the per-note gain.
    pub(in crate::piano) fn timbre_filter_mode(&self) -> Option<u8> {
        if !self.firmware_timbre_gain || self.timbre_filter.table.is_none() {
            return None;
        }
        let class = self
            .sound
            .as_ref()
            .and_then(|sound| sound.firmware_level.as_ref())
            .map(|model| model.class());
        if class == Some(CLAV_CLASS) {
            let raw = timbre_bits(self.timbre, self.timbre_rocker) as usize;
            Some(CLAV_MODES[raw & 7])
        } else {
            mode_for_class(class, raw_of(self.timbre))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::support::*;
    use super::*;
    use crate::engine::Stage4Engine;

    #[test]
    fn the_sound_class_selects_the_mode_of_a_timbre() {
        for (class, timbre, mode) in [
            (1, PianoTimbre::Off, None),
            (1, PianoTimbre::Soft, Some(0x10)),
            (1, PianoTimbre::Mid, Some(0x11)),
            (1, PianoTimbre::Bright, Some(0x12)),
            (2, PianoTimbre::Soft, Some(0x13)),
            (3, PianoTimbre::Dyno2, Some(0x17)),
            (5, PianoTimbre::Soft, Some(0x19)),
            (CLAV_CLASS, PianoTimbre::Off, Some(0x0)),
            (CLAV_CLASS, PianoTimbre::Bright, Some(0x5)),
        ] {
            let l = layer(class, timbre);
            assert_eq!(l.timbre_filter_mode(), mode, "class {class} {timbre:?}");
        }
    }

    #[test]
    fn generic_and_electric_modes_run_their_own_rows() {
        let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-6;
        let soft = played(&mut layer(1, PianoTimbre::Soft));
        assert!(close(soft, [0.2, -0.1]), "{soft:?}");
        let electric = played(&mut layer(2, PianoTimbre::Bright));
        assert!(close(electric, [1.6, -0.8]), "{electric:?}");
        // without a table the gain modes drop the engine contour and add no filter
        let mut bare = layer(1, PianoTimbre::Soft);
        bare.set_timbre_filter_table(None);
        assert_eq!(played(&mut bare), [0.8, -0.4]);
    }

    #[test]
    fn the_rocker_picks_the_clav_mode_and_the_timbre_follows() {
        let mut l = layer(CLAV_CLASS, PianoTimbre::Off);
        for rocker in 0..8 {
            l.set_timbre_rocker(rocker);
            assert_eq!(timbre_bits(l.timbre, l.timbre_rocker), u32::from(rocker));
            assert_eq!(
                l.timbre_filter_mode(),
                Some(CLAV_MODES[usize::from(rocker)])
            );
        }
        l.set_timbre_rocker(14);
        assert_eq!(l.timbre_rocker, Some(6), "three rocker bits");
    }

    #[test]
    fn the_filter_needs_the_opt_in_and_a_table() {
        let mut l = layer(CLAV_CLASS, PianoTimbre::Soft);
        assert_eq!(l.timbre_filter_mode(), Some(1));
        l.firmware_timbre_gain = false;
        assert_eq!(l.timbre_filter_mode(), None, "default off");
        l.firmware_timbre_gain = true;
        l.set_timbre_filter_table(None);
        assert_eq!(
            l.timbre_filter_mode(),
            None,
            "no OS file keeps the engine path"
        );
    }

    #[test]
    fn switching_reads_nothing_and_keeps_the_installed_table() {
        let mut l = layer(CLAV_CLASS, PianoTimbre::Soft);
        let first = l.process_timbre(1.0, 1.0, 1.0 / 48_000.0);
        l.process_timbre(1.0, 1.0, 1.0 / 48_000.0);
        l.set_firmware_piano_timbre(false);
        assert_eq!(l.timbre_filter_mode(), None);
        l.set_firmware_piano_timbre(true);
        assert_eq!(l.timbre_filter_mode(), Some(1), "the table stayed");
        assert_eq!(
            l.process_timbre(1.0, 1.0, 1.0 / 48_000.0),
            first,
            "the states start again"
        );
    }

    #[test]
    fn a_timbre_change_drops_the_program_rocker_value() {
        let mut l = layer(CLAV_CLASS, PianoTimbre::Bright);
        l.timbre_rocker = Some(6);
        l.set_timbre(PianoTimbre::Bright);
        assert_eq!(l.timbre_filter_mode(), Some(0xC), "no change, value kept");
        l.set_timbre(PianoTimbre::Soft);
        assert_eq!(l.timbre_filter_mode(), Some(1));
        l.set_timbre(PianoTimbre::Bright);
        assert_eq!(l.timbre_filter_mode(), Some(0x5));
        assert_eq!(l.timbre_rocker, Some(3), "what an export writes");
    }

    #[test]
    fn the_stored_rocker_value_selects_the_row() {
        let mut l = layer(CLAV_CLASS, PianoTimbre::Bright);
        assert_eq!(l.timbre_filter_mode(), Some(0x5));
        l.timbre_rocker = Some(6);
        assert_eq!(l.timbre_filter_mode(), Some(0xC));
        assert_eq!(l.process_timbre(0.8, -0.4, 1.0 / 48_000.0), [0.4, -0.2]);
        l.timbre = PianoTimbre::Soft;
        assert_eq!(
            l.timbre_filter_mode(),
            Some(1),
            "a stale value gives way to the timbre"
        );
    }

    #[test]
    fn layer_init_keeps_the_installed_table() {
        let mut e = Stage4Engine::new(48_000.0);
        e.piano_a.set_timbre_filter_table(Some(synthetic()));
        let table = e.piano_a.timbre_filter_table().unwrap();
        e.layer_init(crate::engine::LayerInitTarget::All);
        assert!(Arc::ptr_eq(
            &e.piano_a.timbre_filter_table().unwrap(),
            &table
        ));
        assert!(e.piano_b.timbre_filter_table().is_none());
    }

    #[test]
    fn recall_and_paste_from_an_engine_without_a_table_keep_the_installed_one() {
        use crate::engine::StateMask;
        use crate::morph::LayerId;
        let mut e = Stage4Engine::new(48_000.0);
        e.piano_a.set_timbre_filter_table(Some(synthetic()));
        let table = e.piano_a.timbre_filter_table().unwrap();
        let kept = |e: &Stage4Engine| {
            e.piano_a
                .timbre_filter_table()
                .is_some_and(|t| Arc::ptr_eq(&t, &table))
        };
        // an imported Live slot is captured from a scratch engine
        let bare = Stage4Engine::new(48_000.0).capture_state();
        e.apply_state(bare.clone());
        assert!(kept(&e), "apply_state");
        let mut state = bare;
        let mask = StateMask::panel(LayerId::PianoA);
        e.swap_state(&mut state, mask);
        assert!(kept(&e), "swap_state");
        e.swap_state(&mut state, mask);
        assert!(kept(&e), "swap back");
        let mut other = Stage4Engine::new(48_000.0);
        other.copy_layer(LayerId::PianoA);
        e.clipboard = other.clipboard.take();
        e.paste_layer(LayerId::PianoA).unwrap();
        assert!(kept(&e), "paste_layer");
    }

    #[test]
    fn a_swap_and_back_keeps_the_filter_states() {
        use crate::engine::StateMask;
        use crate::morph::LayerId;
        let mut plain = layer(CLAV_CLASS, PianoTimbre::Soft);
        played(&mut plain);
        let second = played(&mut plain);
        let mut e = Stage4Engine::new(48_000.0);
        *e.piano_a = layer(CLAV_CLASS, PianoTimbre::Soft);
        assert_ne!(played(&mut e.piano_a), second, "the row has state");
        let mut state = e.capture_state();
        let mask = StateMask::panel(LayerId::PianoA);
        e.swap_state(&mut state, mask);
        e.swap_state(&mut state, mask);
        assert_eq!(played(&mut e.piano_a), second);
    }

    #[test]
    fn a_swap_with_a_bare_state_and_back_keeps_the_filter_states() {
        use crate::engine::StateMask;
        use crate::morph::LayerId;
        let mut plain = layer(CLAV_CLASS, PianoTimbre::Soft);
        played(&mut plain);
        let second = played(&mut plain);
        let mut e = Stage4Engine::new(48_000.0);
        *e.piano_a = layer(CLAV_CLASS, PianoTimbre::Soft);
        played(&mut e.piano_a);
        // an imported state comes from an engine without a table
        let mut state = Stage4Engine::new(48_000.0).capture_state();
        let mask = StateMask::panel(LayerId::PianoA);
        e.swap_state(&mut state, mask);
        e.swap_state(&mut state, mask);
        assert_eq!(played(&mut e.piano_a), second);
    }
}
