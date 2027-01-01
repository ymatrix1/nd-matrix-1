//! The FX switches of the shared firmware options that are on in the engine default (D1152,
//! D1314a). Each has a `--legacy-*` opt-out; its old opt-in spelling stays accepted.

use crate::fx::FirmwareFx;
use crate::render_opts::FirmwareOptions;

struct Flip {
    opt_in: &'static str,
    opt_out: &'static str,
    field: fn(&mut FirmwareFx) -> &mut bool,
}

/// ASSUMED: the flag spellings here and in `FLIPS` are project-defined (no hardware counterpart);
/// the parse and summary tests below pin them.
const PING_PONG_OPT_IN: &str = "--fx-delay-ping-pong";

/// ASSUMED: project-defined spellings, see `PING_PONG_OPT_IN`.
const FLIPS: [Flip; 10] = [
    Flip {
        opt_in: "--fx-delay-fb-filter",
        opt_out: "--legacy-delay-fb-filter",
        field: |f| &mut f.delay_fb_filter,
    },
    Flip {
        opt_in: PING_PONG_OPT_IN,
        opt_out: "--legacy-delay-ping-pong",
        field: |f| &mut f.delay_ping_pong,
    },
    Flip {
        opt_in: "--pump-clock-law",
        opt_out: "--legacy-pump-clock-law",
        field: |f| &mut f.pump_clock_law,
    },
    Flip {
        opt_in: "--fx-delay-swing",
        opt_out: "--legacy-delay-swing",
        field: |f| &mut f.delay_swing,
    },
    Flip {
        opt_in: "--fx-eq-comp-rate",
        opt_out: "--legacy-eq-comp-rate",
        field: |f| &mut f.eq_comp_rate,
    },
    Flip {
        opt_in: "--fx-mod1-rate-morph",
        opt_out: "--legacy-mod1-rate-morph",
        field: |f| &mut f.mod1_rate_morph,
    },
    Flip {
        opt_in: "--eq-word-laws",
        opt_out: "--legacy-eq-word-laws",
        field: |f| &mut f.eq_word_laws,
    },
    Flip {
        opt_in: "--fx-spring-color",
        opt_out: "--legacy-spring-color",
        field: |f| &mut f.spring_color,
    },
    // D2150: the delay line stage and the firmware Analog mode.
    Flip {
        opt_in: "--fx-delay-line",
        opt_out: "--legacy-delay-line",
        field: |f| &mut f.delay_line,
    },
    Flip {
        opt_in: "--fx-delay-analog",
        opt_out: "--legacy-delay-analog",
        field: |f| &mut f.delay_analog_fw,
    },
];

impl FirmwareOptions {
    /// Applies the opt-in spellings, then the opt-outs (which win). Public so `program_sweep` can
    /// apply them to both of its modes. `--fx-delay-ping-pong` also asks for the analog delay
    /// case, which is not in the default.
    pub fn apply_fx_flip_args(&mut self, args: &[String]) {
        let has = |name: &str| args.iter().any(|a| a == name);
        for flip in &FLIPS {
            let on = (flip.field)(&mut self.fx);
            *on |= has(flip.opt_in);
            if has(flip.opt_out) {
                *on = false;
            }
        }
        self.fx.delay_ping_pong_analog |= has(PING_PONG_OPT_IN);
        self.fx.delay_ping_pong_analog &= self.fx.delay_ping_pong;
    }
}

/// Writes the switches of `opts` to a chain, off included (`merge_on` only switches on).
pub(crate) fn write(opts: &FirmwareFx, chain: &mut FirmwareFx) {
    let mut from = *opts;
    for flip in &FLIPS {
        let on = *(flip.field)(&mut from);
        *(flip.field)(chain) = on;
    }
    chain.delay_ping_pong_analog = opts.delay_ping_pong_analog;
}

/// Names each switch where it differs from what `parts` implies: `legacy-fx-ports` alone means off,
/// anything else (`legacy-mod2` too, which keeps them) means on.
pub(crate) fn summarize(opts: &FirmwareFx, parts: &mut Vec<String>) {
    let implied = !parts.iter().any(|p| p == "legacy-fx-ports");
    let mut opts = *opts;
    for flip in &FLIPS {
        let on = *(flip.field)(&mut opts);
        let analog = flip.opt_in == PING_PONG_OPT_IN && opts.delay_ping_pong_analog;
        if on != implied || analog {
            let name = if on { flip.opt_in } else { flip.opt_out };
            parts.push(name.trim_start_matches("--").into());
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

    fn chains(e: &Stage4Engine, flip: &Flip, on: bool) -> bool {
        e.fx_chains.iter().all(|c| {
            let mut fx = c.firmware_fx;
            *(flip.field)(&mut fx) == on
        })
    }

    #[test]
    fn on_in_the_default_and_a_new_engine_and_off_in_the_older_sets() {
        for flip in &FLIPS {
            for mut set in [FirmwareFx::DEFAULT, FirmwareFx::PARITY, FirmwareFx::ALL] {
                assert!(*(flip.field)(&mut set), "{}", flip.opt_in);
            }
            for mut set in [FirmwareFx::OFF, FirmwareFx::LEGACY, FirmwareFx::PRE_PARITY] {
                assert!(!*(flip.field)(&mut set), "{}", flip.opt_in);
            }
            assert!(chains(&Stage4Engine::new(48_000.0), flip, true));
            let mut legacy = FirmwareOptions::legacy_all().fx;
            assert!(!*(flip.field)(&mut legacy), "{}", flip.opt_in);
        }
        assert_eq!(parse(&[]).summary(), "defaults");
    }

    #[test]
    fn each_opt_out_switches_every_chain_off_and_names_itself() {
        for flip in &FLIPS {
            let o = parse(&[flip.opt_out]);
            let name = flip.opt_out.trim_start_matches("--");
            assert!(o.summary().contains(name), "{}", o.summary());
            // the opt-out also wins over the firmware preset and the opt-in
            let mut all = parse(&["--firmware-all", flip.opt_in, flip.opt_out]).fx;
            assert!(!*(flip.field)(&mut all), "{}", flip.opt_out);
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert!(chains(&e, flip, false), "{}", flip.opt_out);
            parse(&[]).apply_to(&mut e);
            assert!(chains(&e, flip, true), "{}", flip.opt_out);
        }
    }

    #[test]
    fn analog_ping_pong_is_only_on_when_asked_for() {
        assert!(!parse(&[]).fx.delay_ping_pong_analog);
        let o = parse(&[PING_PONG_OPT_IN]);
        assert!(o.fx.delay_ping_pong_analog);
        assert!(
            o.summary().contains("fx-delay-ping-pong"),
            "{}",
            o.summary()
        );
        let off = parse(&[PING_PONG_OPT_IN, "--legacy-delay-ping-pong"]);
        assert!(!off.fx.delay_ping_pong_analog);
    }

    #[test]
    fn the_summary_names_a_switch_relative_to_the_preset() {
        let opt_out = "--legacy-delay-fb-filter";
        // `--legacy-mod2` keeps the filter, so its opt-out must still be named
        let o = parse(&["--legacy-mod2", opt_out]);
        assert!(
            o.summary().contains("legacy-delay-fb-filter"),
            "{}",
            o.summary()
        );
        let o = parse(&["--legacy-mod2"]);
        assert!(
            o.fx.delay_fb_filter && !o.summary().contains("delay-fb"),
            "{}",
            o.summary()
        );
        // `--legacy-fx-ports` drops it, so asking for it back must show
        let o = parse(&["--legacy-fx-ports", "--fx-delay-fb-filter"]);
        assert!(
            o.summary().contains("fx-delay-fb-filter"),
            "{}",
            o.summary()
        );
        let o = parse(&["--legacy-fx-ports"]);
        assert!(!o.summary().contains("legacy-delay"), "{}", o.summary());
        // `--legacy-all` reads as `legacy-mod2`, so what it drops is named
        let o = FirmwareOptions::legacy_all();
        assert!(
            o.summary().contains("legacy-delay-fb-filter"),
            "{}",
            o.summary()
        );
    }
}
