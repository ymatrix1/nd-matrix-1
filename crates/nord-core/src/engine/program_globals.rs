//! Applies the program's GLOBAL effect flags to [`FxSharing`] (opt-in, `--program-fx-global`).
//!
//! Spec: `docs/specs/effects-and-routing.md`, evidence `docs/research/program-globals.md`.

use super::*;

impl Stage4Engine {
    /// Turns the loaded program's GLOBAL flags into [`Stage4Engine::fx_sharing`] while
    /// [`Stage4Engine::program_fx_global`] is set; no-op otherwise. A loaded program replaces the
    /// whole sharing state (GROUP is a panel action no program stores). Allocation free.
    ///
    /// ASSUMED: the source layer is the first sounding layer of scene I. The choice has no effect
    /// on the factory programs, whose flagged effects are stored identically in all seven blocks
    /// (`docs/research/program-globals.md` s3).
    pub(super) fn apply_program_globals(&mut self) {
        if !self.program_fx_global || !self.routing.loaded {
            return;
        }
        let flags = self.routing.global_fx;
        let src = (self.routing.exact_masks[0].trailing_zeros() as usize).min(6);
        let src = |on: bool| on.then_some(src);
        self.fx_sharing = FxSharing {
            delay_global: src(flags.delay),
            comp_global: src(flags.compressor),
            reverb_global: src(flags.reverb),
            piano_group: None,
            synth_group: None,
        };
    }

    /// Switches the program GLOBAL flags on or off. Turning it from off to on applies the loaded
    /// program's flags at once; setting it again, or off, leaves the sharing state as it is.
    pub fn set_program_fx_global(&mut self, on: bool) {
        let was = std::mem::replace(&mut self.program_fx_global, on);
        if !was {
            self.apply_program_globals();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::program_flags::GlobalFxFlags;
    use crate::cbin::ProgramDecoded;

    fn program(global_fx: GlobalFxFlags) -> ProgramDecoded {
        let mut prog = ProgramDecoded::default();
        prog.global.global_fx = global_fx;
        prog.global.section_enable_i = 0b010; // piano only: layer 2 is the first sounding one
        prog.global.scene_1_mask = 0b0000_0100;
        prog
    }

    const ALL: GlobalFxFlags = GlobalFxFlags {
        compressor: true,
        delay: true,
        reverb: true,
    };

    #[test]
    fn off_by_default_a_program_leaves_the_sharing_state_alone() {
        let mut e = Stage4Engine::new(48_000.0);
        e.fx_sharing.piano_group = Some(2);
        e.apply_program(&program(ALL));
        assert_eq!(e.fx_sharing.reverb_global, None);
        assert_eq!(e.fx_sharing.piano_group, Some(2));
    }

    #[test]
    fn on_a_program_sets_its_global_modes_and_clears_group() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_fx_global(true);
        e.fx_sharing.piano_group = Some(2);
        e.apply_program(&program(ALL));
        let want = FxSharing {
            delay_global: Some(2),
            comp_global: Some(2),
            reverb_global: Some(2),
            piano_group: None,
            synth_group: None,
        };
        assert_eq!(e.fx_sharing, want);
        e.apply_program(&program(GlobalFxFlags::default()));
        assert_eq!(e.fx_sharing, FxSharing::default());
    }

    #[test]
    fn switching_on_again_keeps_the_panel_edits() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_fx_global(true);
        e.apply_program(&program(ALL));
        e.fx_sharing = FxSharing::default();
        e.set_program_fx_global(true);
        assert_eq!(e.fx_sharing, FxSharing::default());
    }

    #[test]
    fn switching_on_after_the_load_applies_the_loaded_flags() {
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&program(GlobalFxFlags {
            reverb: true,
            ..Default::default()
        }));
        e.set_program_fx_global(true);
        assert_eq!(e.fx_sharing.reverb_global, Some(2));
        assert_eq!(e.fx_sharing.delay_global, None);
    }
}
