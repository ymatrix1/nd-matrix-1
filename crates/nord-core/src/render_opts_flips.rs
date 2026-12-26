//! The organ and synth switches that are on in [`FirmwareOptions::default`] (D1314a):
//! their `--legacy-*` opt-outs and summary names. The on / off switches (`--b3-percussion-gain`,
//! `--b3-percussion-envelope`, `--vox-vibrato-program`) opt out with `off`.

use crate::render_opts::FirmwareOptions;

struct Flip {
    name: &'static str,
    field: fn(&mut FirmwareOptions) -> &mut bool,
}

/// ASSUMED: the flag spellings are project-defined (no hardware counterpart); the parse and summary
/// tests below pin them.
const FLIPS: [Flip; 8] = [
    // Default by D1169; listed so the summary names the opt-out.
    Flip {
        name: "program-transpose",
        field: |o| &mut o.program_transpose,
    },
    Flip {
        name: "synth-unison-weights",
        field: |o| &mut o.synth_unison_weights,
    },
    Flip {
        name: "synth-settled-rates",
        field: |o| &mut o.synth_settled_rates,
    },
    Flip {
        name: "synth-knob-words",
        field: |o| &mut o.synth_knob_words,
    },
    Flip {
        name: "synth-arp-range-law",
        field: |o| &mut o.synth_arp_range_law,
    },
    Flip {
        name: "synth-voice-pool",
        field: |o| &mut o.synth_fw_voice_pool,
    },
    // D1598a: the ARM's dry gain of Soft percussion.
    Flip {
        name: "b3-percussion-soft-dry",
        field: |o| &mut o.b3_percussion_soft_dry,
    },
    // D0000: the ARM's fold of the top partials.
    Flip {
        name: "b3-top-fold",
        field: |o| &mut o.b3_top_fold,
    },
];

impl FirmwareOptions {
    /// Applies the `--legacy-*` opt-outs; they win over presets and opt-in spellings. Public so
    /// `program_sweep` can apply them to both of its modes.
    pub fn apply_flip_args(&mut self, args: &[String]) {
        for flip in &FLIPS {
            let opt_out = format!("--legacy-{}", flip.name);
            if args.contains(&opt_out) {
                *(flip.field)(self) = false;
            }
        }
    }
}

/// Names each switch that is off.
pub(crate) fn summarize(opts: &FirmwareOptions, parts: &mut Vec<String>) {
    let mut opts = *opts;
    for flip in &FLIPS {
        if !*(flip.field)(&mut opts) {
            parts.push(format!("legacy-{}", flip.name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Stage4Engine;

    fn parse(a: &[&str]) -> FirmwareOptions {
        let a: Vec<String> = a.iter().map(|s| (*s).to_string()).collect();
        FirmwareOptions::from_args_with_env(&a, None).unwrap()
    }

    #[test]
    fn the_flips_are_on_by_default_and_off_in_legacy_all() {
        let (mut new, mut all) = (parse(&[]), parse(&["--firmware-all"]));
        let mut old = FirmwareOptions::legacy_all();
        for flip in &FLIPS {
            assert!(*(flip.field)(&mut new), "{}", flip.name);
            assert!(*(flip.field)(&mut all), "{}", flip.name);
            assert!(!*(flip.field)(&mut old), "{}", flip.name);
        }
        for (on, off) in [
            (new.b3_percussion_gain, old.b3_percussion_gain),
            (new.b3_percussion_envelope, old.b3_percussion_envelope),
            (new.vox_vibrato_program, old.vox_vibrato_program),
        ] {
            assert_eq!((on, off), (Some(true), Some(false)));
        }
        let mut e = Stage4Engine::new(48_000.0);
        old.apply_to(&mut e);
        assert!(!e.organ_a.b3_top_fold_on() && !e.organ_b.b3_top_fold_on());
        new.apply_to(&mut e);
        assert!(e.organ_a.b3_top_fold_on() && e.organ_b.b3_top_fold_on());
        assert!(e.firmware_program_transpose);
        for s in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert!(
                s.unison_fw_weights
                    && s.settled_rates
                    && s.knob_words
                    && s.arp_range_law
                    && s.fw_voice_pool
            );
        }
    }

    #[test]
    fn the_older_soft_dry_spelling_still_parses() {
        let off = parse(&["--b3-percussion-soft-dry", "off"]);
        assert!(!off.b3_percussion_soft_dry);
        assert!(off.summary().contains("legacy-b3-percussion-soft-dry"));
        assert!(parse(&["--b3-percussion-soft-dry", "on"]).b3_percussion_soft_dry);
    }

    #[test]
    fn each_opt_out_turns_its_switch_off_and_names_itself() {
        for flip in &FLIPS {
            let opt_out = format!("--legacy-{}", flip.name);
            let mut o = parse(&["--firmware-all", &opt_out]);
            assert!(!*(flip.field)(&mut o), "{opt_out}");
            assert!(o.summary().contains(&opt_out[2..]), "{}", o.summary());
        }
        let off = parse(&[
            "--b3-percussion-gain",
            "off",
            "--b3-percussion-envelope",
            "off",
            "--vox-vibrato-program",
            "off",
        ]);
        for name in [
            "b3-percussion-gain",
            "b3-percussion-envelope",
            "vox-vibrato-program",
        ] {
            assert!(
                off.summary().contains(&format!("{name}=off")),
                "{}",
                off.summary()
            );
        }
    }
}
