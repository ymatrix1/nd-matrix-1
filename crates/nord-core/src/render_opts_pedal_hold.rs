//! The organ and synth pedal hold switches of the shared firmware options.
//!
//! `--firmware-sustain-hold` (half pedal and sostenuto, `engine/sustain_hold.rs`) and
//! `--firmware-synth-restrike` (a new synth voice for every strike), both from
//! `docs/research/synth-sustped.md` s5. `--pedal-follows-panel` (`engine/pedal_panel.rs`,
//! ASSUMED). Opt-in (D22); plain field writes, safe between blocks.

use crate::engine::Stage4Engine;

/// Applies the three switches to the engine and its three synth layers.
pub fn apply_pedal_hold(
    engine: &mut Stage4Engine,
    hold: bool,
    restrike: bool,
    panel_follows: bool,
) {
    engine.pedals.triple.panel_follows = panel_follows;
    engine.firmware_sustain_hold = hold;
    if !hold {
        engine.drop_sostenuto_holds();
    }
    for synth in [
        &mut engine.synth_a,
        &mut engine.synth_b,
        &mut engine.synth_c,
    ] {
        synth.firmware_restrike = restrike;
    }
    engine.refresh_pedal_routing();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    fn parse(flag: &str) -> FirmwareOptions {
        FirmwareOptions::from_args(&[flag.to_string()]).unwrap()
    }

    #[test]
    fn panel_follow_is_opt_in() {
        for d in [
            FirmwareOptions::default(),
            FirmwareOptions::firmware_all(),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!d.pedal_follows_panel);
        }
        let mut e = Stage4Engine::new(48_000.0);
        let on = parse("--pedal-follows-panel");
        assert!(on.summary().contains("pedal-follows-panel"));
        on.apply_to(&mut e);
        assert!(e.pedals.triple.panel_follows);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.pedals.triple.panel_follows);
    }

    #[test]
    fn both_switches_are_off_by_default_and_reach_the_engine() {
        for d in [
            FirmwareOptions::default(),
            FirmwareOptions::firmware_all(),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!d.sustain_hold && !d.synth_restrike);
        }
        let mut e = Stage4Engine::new(48_000.0);
        let hold = parse("--firmware-sustain-hold");
        assert!(hold.summary().contains("sustain-hold"));
        hold.apply_to(&mut e);
        assert!(e.firmware_sustain_hold && !e.synth_a.firmware_restrike);
        let restrike = parse("--firmware-synth-restrike");
        assert!(restrike.summary().contains("synth-restrike"));
        restrike.apply_to(&mut e);
        assert!(e.synth_a.firmware_restrike && e.synth_c.firmware_restrike);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.firmware_sustain_hold && !e.synth_b.firmware_restrike);
    }
}
