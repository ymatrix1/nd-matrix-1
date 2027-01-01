//! The organ and synth switches that are on in [`FirmwareOptions::default`] (D1314a, D1595):
//! their `--legacy-*` opt-outs and summary names. The on / off switches (`--b3-percussion-gain`,
//! `--b3-percussion-envelope`, `--vox-vibrato-program`) opt out with `off`.

use crate::render_opts::FirmwareOptions;

/// ASSUMED: project-defined spelling (no hardware counterpart).
const SETTLED_RATES_OPT_OUT: &str = "--legacy-synth-settled-rates";

struct Flip {
    name: &'static str,
    field: fn(&mut FirmwareOptions) -> &mut bool,
}

/// ASSUMED: the flag spellings are project-defined (no hardware counterpart); the parse and summary
/// tests below pin them.
const FLIPS: [Flip; 18] = [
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
        name: "synth-knob-words",
        field: |o| &mut o.synth_knob_words,
    },
    Flip {
        name: "synth-arp-range-law",
        field: |o| &mut o.synth_arp_range_law,
    },
    // D1595: four of the synth switches of the owner's approval. `--legacy-all` turns them off too.
    Flip {
        name: "synth-fw-fm",
        field: |o| &mut o.synth_fw_fm,
    },
    Flip {
        name: "synth-filter-drive",
        field: |o| &mut o.synth_filter_drive,
    },
    Flip {
        name: "synth-lfo-unipolar",
        field: |o| &mut o.synth_lfo_unipolar,
    },
    // D2026: the pitch LFO only goes up except with the triangle.
    Flip {
        name: "synth-lfo-pitch-unipolar",
        field: |o| &mut o.synth_lfo_pitch_unipolar,
    },
    Flip {
        name: "synth-stage3",
        field: |o| &mut o.synth_stage3,
    },
    // D1678a: the firmware LFO generator.
    Flip {
        name: "synth-fw-lfo-gen",
        field: |o| &mut o.synth_fw_lfo_gen,
    },
    // The ARM holds the notes of a program that stores KB Hold on.
    Flip {
        name: "program-kb-hold",
        field: |o| &mut o.program_kb_hold,
    },
    // A program's Extern and Aux KB settings apply when it loads (D1974).
    Flip {
        name: "program-extern",
        field: |o| &mut o.program_extern,
    },
    Flip {
        name: "synth-voice-pool",
        field: |o| &mut o.synth_fw_voice_pool,
    },
    Flip {
        name: "synth-sample-silence",
        field: |o| &mut o.synth_sample_silence,
    },
    // D1598a: the ARM's dry gain of Soft percussion.
    Flip {
        name: "b3-percussion-soft-dry",
        field: |o| &mut o.b3_percussion_soft_dry,
    },
    // D1883: the ARM's fold of the top partials.
    Flip {
        name: "b3-top-fold",
        field: |o| &mut o.b3_top_fold,
    },
    // D1966: the program's pitch stick and the Synth bend law, on by default.
    Flip {
        name: "program-performance",
        field: |o| &mut o.program_performance,
    },
    Flip {
        name: "synth-pstick-law",
        field: |o| &mut o.synth_pstick_law,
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
        // Opt-in again; the older opt-out spelling still wins over `--firmware-all`.
        if args.iter().any(|a| a == SETTLED_RATES_OPT_OUT) {
            self.synth_settled_rates = false;
        }
    }
}

/// Names each switch that is off.
pub(crate) fn summarize(opts: &FirmwareOptions, parts: &mut Vec<String>) {
    if opts.synth_settled_rates {
        parts.push("synth-settled-rates".into());
    }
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
                    && s.knob_words
                    && s.arp_range_law
                    && s.fw_voice_pool
                    && s.sample_silence
            );
            assert!(s.fw_fm_voice && s.fw_filter_drive && !s.unison_sync);
            assert!(s.fw_lfo_unipolar && s.fw_stage3 && !s.fw_cutoff);
        }
    }

    #[test]
    fn a_new_layer_has_the_four_synth_switches_on_and_a_legacy_layer_off() {
        let four = |s: &crate::synth::SynthLayer| {
            [
                s.fw_fm_voice,
                s.fw_filter_drive,
                s.fw_lfo_unipolar,
                s.fw_stage3,
            ]
        };
        let e = Stage4Engine::new(48_000.0);
        for s in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert_eq!(four(s), [true; 4]);
        }
        assert_eq!(
            four(&crate::synth::SynthLayer::legacy(48_000.0)),
            [false; 4]
        );
        assert_eq!(parse(&[]).summary(), "defaults");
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
