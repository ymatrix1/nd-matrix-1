//! Flip batch 2: the switches that move the native default onto what the firmware and the LLE do
//! (decision record of the flip batch 2 pull request). Each has a `--legacy-*` opt-out covered by
//! `--legacy-all`; the old opt-in spellings stay accepted. None of them reads the OS update file.

use crate::fx::FirmwareFx;
use crate::render_opts::FirmwareOptions;

struct Fx {
    opt_in: &'static str,
    opt_out: &'static str,
    field: fn(&mut FirmwareFx) -> &mut bool,
}

const FX: [Fx; 5] = [
    Fx {
        opt_in: "--fx-delay-analog",
        opt_out: "--legacy-delay-analog",
        field: |f| &mut f.delay_analog_fw,
    },
    Fx {
        opt_in: "--fx-delay-loop-latency",
        opt_out: "--legacy-delay-loop-latency",
        field: |f| &mut f.delay_loop_latency,
    },
    Fx {
        opt_in: "--fx-delay-loop-latency-units",
        opt_out: "--legacy-delay-loop-latency-units",
        field: |f| &mut f.delay_loop_latency_units,
    },
    Fx {
        opt_in: "--fx-mod2-unit-words",
        opt_out: "--legacy-mod2-unit-words",
        field: |f| &mut f.mod2_unit_words,
    },
    Fx {
        opt_in: "--fx-mod2-fw-rate",
        opt_out: "--legacy-mod2-fw-rate",
        field: |f| &mut f.mod2_fw_rate,
    },
];

struct Synth {
    opt_in: &'static str,
    opt_out: &'static str,
    field: fn(&mut FirmwareOptions) -> &mut bool,
}

const SYNTH: [Synth; 1] = [Synth {
    opt_in: "--synth-vibrato-law",
    opt_out: "--legacy-synth-vibrato-law",
    field: |o| &mut o.synth_vibrato_law,
}];

impl FirmwareOptions {
    /// Applies the opt-in spellings, then the opt-outs (which win). Public so `program_sweep` can
    /// apply them to both of its modes.
    pub fn apply_batch2_args(&mut self, args: &[String]) {
        let has = |name: &str| args.iter().any(|a| a == name);
        for p in &FX {
            let on = (p.field)(&mut self.fx);
            *on |= has(p.opt_in);
            if has(p.opt_out) {
                *on = false;
            }
        }
        for p in &SYNTH {
            let on = (p.field)(self);
            *on |= has(p.opt_in);
            if has(p.opt_out) {
                *on = false;
            }
        }
    }
}

/// Writes the FX switches of `opts` to a chain, off included (`merge_on` only switches on).
pub(crate) fn write(opts: &FirmwareFx, chain: &mut FirmwareFx) {
    let mut from = *opts;
    for p in &FX {
        let on = *(p.field)(&mut from);
        *(p.field)(chain) = on;
    }
}

/// Names each switch that differs from what `parts` implies: the synth ones are on unless named,
/// the FX ones follow `legacy-fx-ports` (off there).
pub(crate) fn summarize(opts: &FirmwareOptions, parts: &mut Vec<String>) {
    let fx_implied = !parts.iter().any(|p| p == "legacy-fx-ports");
    let mut o = *opts;
    for p in &FX {
        let on = *(p.field)(&mut o.fx);
        if on != fx_implied {
            let name = if on { p.opt_in } else { p.opt_out };
            parts.push(name.trim_start_matches("--").into());
        }
    }
    for p in &SYNTH {
        if !*(p.field)(&mut o) {
            parts.push(p.opt_out.trim_start_matches("--").into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{LayerInitTarget, Stage4Engine};

    fn parse(a: &[&str]) -> FirmwareOptions {
        let a: Vec<String> = a.iter().map(|s| (*s).to_string()).collect();
        FirmwareOptions::from_args_with_env(&a, None).unwrap()
    }

    /// The five FX switches and the synth one.
    fn values(o: &FirmwareOptions) -> Vec<bool> {
        let mut o = *o;
        let mut v: Vec<bool> = FX.iter().map(|p| *(p.field)(&mut o.fx)).collect();
        v.extend(SYNTH.iter().map(|p| *(p.field)(&mut o)));
        v
    }

    fn engine_state(e: &Stage4Engine) -> Vec<bool> {
        let fx = |f: fn(&FirmwareFx) -> bool| e.fx_chains.iter().all(|c| f(&c.firmware_fx));
        let synth = [&e.synth_a, &e.synth_b, &e.synth_c];
        vec![
            fx(|f| f.delay_analog_fw),
            fx(|f| f.delay_loop_latency),
            fx(|f| f.delay_loop_latency_units),
            fx(|f| f.mod2_unit_words),
            fx(|f| f.mod2_fw_rate),
            synth.iter().all(|s| s.fw_vibrato_law),
        ]
    }

    const OPT_OUTS: [&str; 6] = [
        "--legacy-delay-analog",
        "--legacy-delay-loop-latency",
        "--legacy-delay-loop-latency-units",
        "--legacy-mod2-unit-words",
        "--legacy-mod2-fw-rate",
        "--legacy-synth-vibrato-law",
    ];

    #[test]
    fn a_new_engine_and_the_default_options_have_every_switch_on() {
        assert_eq!(engine_state(&Stage4Engine::new(48_000.0)), [true; 6]);
        for o in [parse(&[]), parse(&["--firmware-all"])] {
            assert_eq!(values(&o), [true; 6]);
        }
        assert_eq!(parse(&[]).summary(), "defaults");
        let mut e = Stage4Engine::new(48_000.0);
        parse(&[]).apply_to(&mut e);
        assert_eq!(engine_state(&e), [true; 6]);
    }

    #[test]
    fn each_opt_out_turns_its_own_switch_off_and_names_itself() {
        for (i, flag) in OPT_OUTS.iter().enumerate() {
            let o = parse(&[flag]);
            let want: Vec<bool> = (0..6).map(|k| k != i).collect();
            assert_eq!(values(&o), want, "{flag}");
            assert!(o.summary().contains(&flag[2..]), "{}", o.summary());
            assert!(!values(&parse(&["--firmware-all", flag]))[i], "{flag}");
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert_eq!(engine_state(&e), want, "{flag}");
            e.layer_init(LayerInitTarget::All);
            assert_eq!(engine_state(&e), want, "Layer Init keeps {flag}");
            parse(&[]).apply_exact(&mut e);
            assert_eq!(engine_state(&e), [true; 6], "{flag} reverts");
        }
    }

    #[test]
    fn legacy_all_turns_every_switch_off() {
        let o = parse(&["--legacy-all"]);
        assert_eq!(values(&o), [false; 6]);
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(engine_state(&e), [false; 6]);
        // the opt-in spellings still switch a port back on over the preset
        let o = parse(&["--legacy-all", "--synth-vibrato-law", "--fx-mod2-fw-rate"]);
        assert!(o.synth_vibrato_law && o.fx.mod2_fw_rate && !o.fx.mod2_unit_words);
    }
}
