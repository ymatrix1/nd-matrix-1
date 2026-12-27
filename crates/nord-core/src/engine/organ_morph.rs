//! Morph on the Organ drawbars (manual p.19: Morph destinations while PRESET is on), opt-in
//! behind `Stage4Engine::organ_drawbar_morph` (`--organ-drawbar-morph`).

use super::*;

impl Stage4Engine {
    /// Moves both Organ presets by their stored drawbar depths, or restores them while the switch
    /// is off. Allocation free.
    pub(super) fn apply_organ_drawbar_morph(&mut self) {
        let ctrl = self.render_controllers();
        let ctrl = self.organ_drawbar_morph.then_some(&ctrl);
        self.organ_a.set_drawbar_morph(ctrl);
        self.organ_b.set_drawbar_morph(ctrl);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(on: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.organ_drawbar_morph = on;
        e.organ_a.drawbars = [0, 0, 8, 0, 0, 0, 0, 0, 0];
        e.organ_a.drawbar_morph[0].wheel = 1.0;
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller: cc::MOD_WHEEL,
            value: 127,
        });
        e.render_frame();
        e
    }

    #[test]
    fn the_wheel_moves_the_drawbar_only_with_the_switch() {
        assert!(!Stage4Engine::new(48_000.0).organ_drawbar_morph);
        assert_eq!(engine(false).organ_a.active_drawbars()[0], 0);
        let mut on = engine(true);
        assert_eq!(on.organ_a.active_drawbars()[0], 8);
        assert_eq!(on.organ_a.drawbars[0], 0, "the stored preset is kept");
        on.organ_drawbar_morph = false;
        on.render_frame();
        assert_eq!(on.organ_a.active_drawbars()[0], 0);
    }

    #[test]
    fn a_program_brings_its_depths_and_stores_them_back() {
        let mut e = Stage4Engine::new(48_000.0);
        let mut org = crate::cbin::OrganPresetDecoded::default();
        org.drawbars_b_morph[4].aftertouch = -0.5;
        e.apply_organ_section(&org);
        assert_eq!(e.organ_b.drawbar_morph[4].aftertouch, -0.5);
    }

    #[test]
    fn the_flag_turns_the_switch_on() {
        use crate::render_opts::FirmwareOptions;
        let on = FirmwareOptions::from_args(&["--organ-drawbar-morph".to_string()]).unwrap();
        assert!(on.organ_drawbar_morph && on.summary().contains("organ-drawbar-morph"));
    }
}
