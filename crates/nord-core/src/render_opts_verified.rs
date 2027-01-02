//! The second set of firmware ports that joined the engine default (D1314b): the organ and piano
//! Octave Shift limit by key zone, the `.npno` stream edge taps, the firmware Osc Ctrl law and its
//! velocity factor, the Mono priority Off return order, the sample tail filter, and three FX words
//! (the compressor's second detector, the Flanger / Vibe variation words, Mod 1 under the Master
//! Clock). Each has a `--legacy-*` opt-out, covered by `--legacy-all`; the old opt-in spellings
//! stay accepted. The `Pipe2` wave of the same batch needs the OS update file, so its default
//! is set with the other file backed organ tables (`render_opts_organ_click.rs`).

use crate::fx::FirmwareFx;
use crate::render_opts::FirmwareOptions;

/// The value of one switch in `FirmwareOptions`.
type Field = fn(&mut FirmwareOptions) -> &mut bool;

/// One switch of this set.
struct Verified {
    opt_out: &'static str,
    field: Field,
}

/// The FX switches. `--legacy-fx-ports` implies them off, like the other FX ports.
///
/// ASSUMED: the flag spellings are project-defined (no hardware counterpart); the tests below pin
/// them. The evidence of each switch is on its field in [`FirmwareFx`].
const FX: [Verified; 3] = [
    Verified {
        opt_out: "--legacy-compressor-limiter",
        field: |o| &mut o.fx.compressor_limiter,
    },
    Verified {
        opt_out: "--legacy-mod2-variation-words",
        field: |o| &mut o.fx.mod2_variation_words,
    },
    Verified {
        opt_out: "--legacy-mod1-clock",
        field: |o| &mut o.fx.mod1_clock,
    },
];

/// The other switches, ASSUMED spellings as for [`FX`].
const ENGINE: [Verified; 18] = [
    Verified {
        opt_out: "--legacy-organ-octave-limit",
        field: |o| &mut o.organ_octave_limit,
    },
    Verified {
        opt_out: "--legacy-piano-octave-limit",
        field: |o| &mut o.piano_octave_limit,
    },
    Verified {
        opt_out: "--legacy-piano-keyup",
        field: |o| &mut o.piano_key_up,
    },
    Verified {
        opt_out: "--legacy-piano-hold-decay",
        field: |o| &mut o.piano_hold_decay,
    },
    Verified {
        opt_out: "--legacy-piano-shaped-release",
        field: |o| &mut o.piano_shaped_release,
    },
    Verified {
        opt_out: "--legacy-piano-clav-release",
        field: |o| &mut o.piano_clav_release,
    },
    Verified {
        opt_out: "--legacy-piano-harpsichord-touch",
        field: |o| &mut o.piano_harpsichord_touch,
    },
    Verified {
        opt_out: "--legacy-piano-dyn-comp-law",
        field: |o| &mut o.piano_dyn_comp_law,
    },
    Verified {
        opt_out: "--legacy-piano-top-dampers",
        field: |o| &mut o.piano_top_undamped,
    },
    Verified {
        opt_out: "--legacy-piano-stream-edges",
        field: |o| &mut o.piano_stream_edges,
    },
    Verified {
        opt_out: "--legacy-synth-fw-osc-ctrl",
        field: |o| &mut o.synth_fw_osc_ctrl,
    },
    Verified {
        opt_out: "--legacy-synth-osc-ctrl-env-velocity",
        field: |o| &mut o.synth_osc_ctrl_env_velocity,
    },
    Verified {
        opt_out: "--legacy-synth-mono-return-law",
        field: |o| &mut o.synth_mono_return_law,
    },
    Verified {
        opt_out: "--legacy-synth-mono-hold-window",
        field: |o| &mut o.synth_mono_hold_window,
    },
    Verified {
        opt_out: "--legacy-synth-mono-restart",
        field: |o| &mut o.synth_mono_restart,
    },
    Verified {
        opt_out: "--legacy-sample-zone-select",
        field: |o| &mut o.sample_zone_fw,
    },
    Verified {
        opt_out: "--legacy-sound-change-cut",
        field: |o| &mut o.seamless_sound_change,
    },
    Verified {
        opt_out: "--legacy-sample-deemphasis",
        field: |o| &mut o.sample_deemphasis,
    },
];

/// The opt-out of the fixed Osc Ctrl of WAVE / PURE pulses (D1314, `render_opts_ported.rs`).
const FIXED_OSC_CTRL_OPT_OUT: &str = "--legacy-fixed-osc-ctrl";

/// ASSUMED: the opt-out spelling of the `Pipe2` wave; `--pipe2-wave off` does the same.
pub(crate) const PIPE2_OPT_OUT: &str = "--legacy-pipe2-wave";
/// ASSUMED: the opt-out spelling of the Pipe wheel steps; `--pipe-steps off` does the same.
pub(crate) const PIPE_STEPS_OPT_OUT: &str = "--legacy-pipe-steps";

impl FirmwareOptions {
    /// Applies the `--legacy-*` opt-outs; they win over presets and opt-in spellings. Public so
    /// `program_sweep` can apply them to both of its modes.
    pub fn apply_verified_args(&mut self, args: &[String]) {
        let has = |name: &str| args.iter().any(|a| a == name);
        for v in FX.iter().chain(&ENGINE) {
            if has(v.opt_out) {
                *(v.field)(self) = false;
            }
        }
        // The firmware law implies fixed waves: without this the D1314 opt-out would do nothing.
        if has(FIXED_OSC_CTRL_OPT_OUT) {
            self.synth_fw_osc_ctrl = false;
        }
        if has(PIPE2_OPT_OUT) {
            self.pipe2_wave = Some(false);
        }
        if has(PIPE_STEPS_OPT_OUT) {
            self.pipe_steps = Some(false);
        }
    }
}

/// Writes the FX switches of `opts` to a chain, off included (`merge_on` only switches on).
pub(crate) fn write(opts: &FirmwareFx, chain: &mut FirmwareFx) {
    chain.compressor_limiter = opts.compressor_limiter;
    chain.mod2_variation_words = opts.mod2_variation_words;
    chain.mod1_clock = opts.mod1_clock;
}

/// Names the switches that are off: the FX ones follow `legacy-fx-ports` (off there). The `Pipe2`
/// wave prints with the other organ switches (`pipe2-wave=off`).
pub(crate) fn summarize(opts: &FirmwareOptions, parts: &mut Vec<String>) {
    let fx_implied = !parts.iter().any(|p| p == "legacy-fx-ports");
    let mut o = *opts;
    for (list, implied) in [(&FX[..], fx_implied), (&ENGINE[..], true)] {
        for v in list {
            let on = *(v.field)(&mut o);
            if on != implied {
                let name = v.opt_out.trim_start_matches("--");
                // only reachable off under `legacy-fx-ports`: the old opt-in spelling turned it on
                let name = if on {
                    name.trim_start_matches("legacy-")
                } else {
                    name
                };
                parts.push(name.into());
            }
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

    fn values(o: &FirmwareOptions) -> Vec<bool> {
        let mut o = *o;
        FX.iter()
            .chain(&ENGINE)
            .map(|v| *(v.field)(&mut o))
            .collect()
    }

    /// The state of the twenty one switches on an engine, in the order of [`values`].
    fn engine_state(e: &Stage4Engine) -> Vec<bool> {
        let fx = |f: fn(&FirmwareFx) -> bool| e.fx_chains.iter().all(|c| f(&c.firmware_fx));
        let synth = |f: fn(&crate::synth::SynthLayer) -> bool| {
            [&e.synth_a, &e.synth_b, &e.synth_c].iter().all(|s| f(s))
        };
        vec![
            fx(|f| f.compressor_limiter),
            fx(|f| f.mod2_variation_words),
            fx(|f| f.mod1_clock),
            e.organ_octave_limit,
            e.piano_octave_limit,
            e.piano_a.firmware_key_up && e.piano_b.firmware_key_up,
            e.piano_a.firmware_hold_decay && e.piano_b.firmware_hold_decay,
            e.piano_a.firmware_shaped_release && e.piano_b.firmware_shaped_release,
            e.piano_a.firmware_clav_release && e.piano_b.firmware_clav_release,
            e.piano_a.firmware_harpsichord_touch && e.piano_b.firmware_harpsichord_touch,
            e.piano_a.firmware_dyn_comp_law && e.piano_b.firmware_dyn_comp_law,
            e.piano_a.firmware_top_undamped && e.piano_b.firmware_top_undamped,
            e.piano_a.firmware_stream_edges && e.piano_b.firmware_stream_edges,
            synth(|s| s.fw_osc_ctrl),
            synth(|s| s.osc_ctrl_env_fw_velocity),
            synth(|s| s.mono_return_law),
            synth(|s| s.mono_hold_window),
            synth(|s| s.mono_restart),
            synth(|s| s.sample_zone_fw),
            !e.synth_a.cut_on_sound_change && !e.piano_a.cut_on_sound_change,
            synth(|s| s.sample_deemphasis),
        ]
    }

    #[test]
    fn a_new_engine_and_the_default_options_have_every_switch_on() {
        assert_eq!(engine_state(&Stage4Engine::new(48_000.0)), [true; 21]);
        for o in [parse(&[]), parse(&["--firmware-all"])] {
            assert_eq!(values(&o), [true; 21]);
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert_eq!(engine_state(&e), [true; 21]);
        }
        assert_eq!(parse(&[]).summary(), "defaults");
    }

    #[test]
    fn each_opt_out_turns_its_own_switch_off_and_names_itself() {
        let flags: Vec<&str> = FX.iter().chain(&ENGINE).map(|v| v.opt_out).collect();
        for (i, flag) in flags.iter().enumerate() {
            let o = parse(&[flag]);
            let want: Vec<bool> = (0..21).map(|k| k != i).collect();
            assert_eq!(values(&o), want, "{flag}");
            assert!(o.summary().contains(&flag[2..]), "{}", o.summary());
            assert!(!values(&parse(&["--firmware-all", flag]))[i], "{flag}");
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert_eq!(engine_state(&e), want, "{flag}");
            parse(&[]).apply_exact(&mut e);
            assert_eq!(engine_state(&e), [true; 21], "{flag} reverts");
            o.apply_exact(&mut e);
            assert_eq!(engine_state(&e), want, "{flag} exact");
        }
    }

    #[test]
    fn legacy_all_turns_every_switch_off() {
        let o = parse(&["--legacy-all"]);
        assert_eq!(values(&o), [false; 21]);
        assert_eq!(o.pipe2_wave, Some(false));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(engine_state(&e), [false; 21]);
    }

    #[test]
    fn the_fixed_osc_ctrl_opt_out_also_drops_the_law_that_implies_it() {
        let o = parse(&["--legacy-fixed-osc-ctrl"]);
        assert!(!o.synth_fixed_osc_ctrl && !o.synth_fw_osc_ctrl);
        let o = parse(&["--legacy-synth-fw-osc-ctrl"]);
        assert!(o.synth_fixed_osc_ctrl && !o.synth_fw_osc_ctrl);
    }

    #[test]
    fn the_pipe_steps_opt_out_is_off_and_wins() {
        for args in [&["--legacy-pipe-steps"][..], &["--legacy-all"]] {
            let o = parse(args);
            assert_eq!(o.pipe_steps, Some(false), "{args:?}");
            assert!(o.summary().contains("pipe-steps=off"), "{}", o.summary());
        }
    }

    #[test]
    fn a_readable_update_file_turns_the_pipe_steps_on_by_default() {
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let parsed = |a: &[&str]| {
            let a: Vec<String> = a.iter().map(|s| (*s).to_string()).collect();
            FirmwareOptions::from_args_with_env(&a, Some(&path)).unwrap()
        };
        assert_eq!(parsed(&[]).pipe_steps, Some(true));
        assert_eq!(parsed(&["--firmware-all"]).pipe_steps, Some(true));
        assert_eq!(parsed(&["--legacy-pipe-steps"]).pipe_steps, Some(false));
        assert_eq!(parsed(&["--pipe-steps", "off"]).pipe_steps, Some(false));
        let preset = FirmwareOptions::firmware_all().with_organ_tables_of(Some(&path));
        assert_eq!(preset.pipe_steps, Some(true));
        let mut e = Stage4Engine::new(48_000.0);
        parsed(&[]).apply_to(&mut e);
        assert!(e.organ_a.pipe_steps_loaded() && e.organ_b.pipe_steps_loaded());
    }

    #[test]
    fn the_pipe2_opt_out_is_off_and_wins() {
        let o = parse(&["--legacy-pipe2-wave"]);
        assert_eq!(o.pipe2_wave, Some(false));
        assert!(o.summary().contains("pipe2-wave=off"), "{}", o.summary());
    }
}
