//! Census of the programs whose Piano / Synth layers feed the `TO ROTARY` bus (`to_rotary_census`
//! binary, `docs/research/leslie-bus.md`): the programs `--leslie-bus firmware` changes.
//!
//! The program is loaded into the engine, and a layer counts under the condition the mix stage
//! uses (`engine/mix.rs`: layer 2..7 with `AmpCabinet::ToRotary`), if a scene switches it on.
//! Numbers only: no program, firmware or sample content (D20, D128).

use nord_core::cbin::ProgramDecoded;
use nord_core::engine::{FirmwareRouting, Stage4Engine};
use nord_core::fx::AmpCabinet;

/// Counts of programs.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Census {
    pub programs: usize,
    /// A Piano or Synth layer on in scene I or II is routed `TO ROTARY`.
    pub affected: usize,
    /// Of `affected`: routed and on in scene I (heard right after the program load).
    pub scene_i: usize,
    /// Of `affected`: at least one routed Piano layer.
    pub piano: usize,
    /// Of `affected`: at least one routed Synth layer.
    pub synth: usize,
    /// Of `affected`: an Organ layer is on in a scene that also has a routed layer on.
    pub with_organ: usize,
    /// Programs that store amp type 7 on an enabled layer whose Amp is off (not routed by the
    /// loader, so not in `affected`).
    pub stored_with_amp_off: usize,
}

impl Census {
    /// Adds one program, loaded into a fresh `engine`.
    pub fn add(&mut self, engine: &mut Stage4Engine, prog: &ProgramDecoded) {
        engine.set_firmware_routing(FirmwareRouting::On);
        engine.apply_program(prog);
        engine.apply_fx_sharing();
        self.programs += 1;
        let (one, two) = (engine.scene.scene_1_mask, engine.scene.scene_2_mask);
        // layers follow `LayerId`: 0..2 organ, 2..4 piano, 4..7 synth
        let routed: Vec<usize> = (2..7)
            .filter(|&i| {
                engine.fx_chains[i].amp_cabinet == AmpCabinet::ToRotary
                    && (one | two) & (1 << i) != 0
            })
            .collect();
        if !routed.is_empty() {
            self.affected += 1;
            self.scene_i += usize::from(routed.iter().any(|&i| one & (1 << i) != 0));
            self.piano += usize::from(routed.iter().any(|&i| i < 4));
            self.synth += usize::from(routed.iter().any(|&i| i >= 4));
            self.with_organ += usize::from(
                [one, two]
                    .iter()
                    .any(|&mask| mask & 0b11 != 0 && routed.iter().any(|&i| mask & (1 << i) != 0)),
            );
        }
        let (p, s) = (&prog.piano, &prog.synth);
        let stored_off = [
            (p.layer_a.enabled, &p.fx_a),
            (p.layer_b.enabled, &p.fx_b),
            (s.layer_a.enabled, &s.fx_a),
            (s.layer_b.enabled, &s.fx_b),
            (s.layer_c.enabled, &s.fx_c),
        ]
        .iter()
        .any(|(on, fx)| *on && !fx.amp_enabled && fx.amp_mode() == 7);
        self.stored_with_amp_off += usize::from(stored_off);
    }

    /// `name,programs` rows.
    pub fn to_csv(&self) -> String {
        [
            ("programs", self.programs),
            ("affected", self.affected),
            ("affected_scene_i", self.scene_i),
            ("affected_piano", self.piano),
            ("affected_synth", self.synth),
            ("affected_with_organ", self.with_organ),
            ("stored_with_amp_off", self.stored_with_amp_off),
        ]
        .iter()
        .fold("count,programs\n".to_string(), |s, (k, v)| {
            format!("{s}{k},{v}\n")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(prog: &ProgramDecoded) -> Census {
        let mut c = Census::default();
        c.add(&mut Stage4Engine::new(48_000.0), prog);
        c
    }

    #[test]
    fn a_routed_piano_layer_that_is_on_counts() {
        let mut prog = ProgramDecoded::default();
        prog.piano.layer_a.enabled = true;
        prog.piano.fx_a.amp_enabled = true;
        prog.piano.fx_a.amp_type_new = 7;
        prog.global.section_enable_i = 0b010;
        prog.global.scene_1_mask = 1 << 2;
        let c = count(&prog);
        assert_eq!((c.affected, c.piano, c.synth, c.scene_i), (1, 1, 0, 1));
        assert!(c.to_csv().contains("affected,1\n"));

        prog.piano.fx_a.amp_enabled = false;
        let c = count(&prog);
        assert_eq!((c.affected, c.stored_with_amp_off), (0, 1));
    }

    #[test]
    fn the_organ_counts_only_in_a_scene_that_plays_a_routed_layer() {
        let mut prog = ProgramDecoded::default();
        prog.organ.layer_a_enabled = true;
        prog.piano.layer_a.enabled = true;
        prog.piano.fx_a.amp_enabled = true;
        prog.piano.fx_a.amp_type_new = 7;
        // scene I: the piano section only; an enabled section without a layer would play layer A
        prog.global.section_enable_i = 0b010;
        prog.global.section_enable_ii = 0b001;
        prog.global.scene_1_mask = 1 << 2;
        prog.global.scene_2_mask = 1;
        let c = count(&prog);
        assert_eq!((c.affected, c.with_organ), (1, 0));

        prog.global.section_enable_ii = 0b011;
        prog.global.scene_2_mask = 1 | 1 << 2;
        let c = count(&prog);
        assert_eq!((c.affected, c.with_organ), (1, 1));
    }

    #[test]
    fn a_program_without_the_route_does_not_count() {
        let c = count(&ProgramDecoded::default());
        assert_eq!((c.programs, c.affected), (1, 0));
    }
}
