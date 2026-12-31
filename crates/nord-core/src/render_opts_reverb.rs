//! The multi-tap reverb's pointer words of the shared firmware options. The firmware's words are
//! the engine default, so they have the `--legacy-reverb-ring-words` opt-out; the old opt-in
//! spelling `--fx-reverb-ring-words` stays accepted. The reverb's `f32` format (on by default) has
//! the same pair: `--fx-reverb-f32` and `--legacy-reverb-f32`.

use crate::fx::FirmwareFx;
use crate::render_opts::FirmwareOptions;

/// ASSUMED: the flag spellings are project-defined (no hardware counterpart); the parse and
/// summary tests below pin them.
const OPT_IN: &str = "--fx-reverb-ring-words";
/// ASSUMED: project-defined like `OPT_IN`, pinned by the same tests.
const OPT_OUT: &str = "--legacy-reverb-ring-words";
/// ASSUMED: project-defined like `OPT_IN` (`FirmwareFx::reverb_f32`, on by default).
const F32: &str = "--fx-reverb-f32";
/// ASSUMED: project-defined like `OPT_IN`, the opt-out to the 40-bit path (it wins).
const F32_OUT: &str = "--legacy-reverb-f32";

/// ASSUMED: project-defined like `OPT_IN` (`FirmwareFx::reverb_call_rate`, on by default).
const CALL_RATE: &str = "--fx-reverb-call-rate";
/// ASSUMED: project-defined like `OPT_IN`, the opt-out (it wins).
const CALL_RATE_OUT: &str = "--legacy-reverb-call-rate";
/// ASSUMED: project-defined like `OPT_IN` (`FirmwareFx::reverb_piano_routine`, on by default).
const PIANO_ROUTINE: &str = "--fx-reverb-piano-routine";
/// ASSUMED: project-defined like `OPT_IN`, the opt-out (it wins).
const PIANO_ROUTINE_OUT: &str = "--legacy-reverb-piano-routine";

impl FirmwareOptions {
    /// Applies the opt-in spelling, then the opt-out (which wins). Public so `program_sweep` can
    /// apply them to both of its modes.
    pub fn apply_reverb_words_args(&mut self, args: &[String]) {
        let has = |name: &str| args.iter().any(|a| a == name);
        self.fx.reverb_ring_words |= has(OPT_IN);
        self.fx.reverb_call_rate |= has(CALL_RATE);
        self.fx.reverb_piano_routine |= has(PIANO_ROUTINE);
        if has(CALL_RATE_OUT) {
            self.fx.reverb_call_rate = false;
        }
        if has(PIANO_ROUTINE_OUT) {
            self.fx.reverb_piano_routine = false;
        }
        if has(OPT_OUT) {
            self.fx.reverb_ring_words = false;
        }
        self.fx.reverb_f32 |= has(F32);
        if has(F32_OUT) {
            self.fx.reverb_f32 = false;
        }
    }
}

/// Writes the switch of `opts` to a chain, off included (`merge_on` only switches on).
pub(crate) fn write(opts: &FirmwareFx, chain: &mut FirmwareFx) {
    chain.reverb_ring_words = opts.reverb_ring_words;
    chain.reverb_call_rate = opts.reverb_call_rate;
    chain.reverb_piano_routine = opts.reverb_piano_routine;
}

/// Names the switch where it differs from what `parts` implies: `legacy-fx-ports` alone means
/// off, anything else means on.
pub(crate) fn summarize(opts: &FirmwareFx, parts: &mut Vec<String>) {
    let implied = !parts.iter().any(|p| p == "legacy-fx-ports");
    if opts.reverb_piano_routine != implied {
        let name = if opts.reverb_piano_routine {
            PIANO_ROUTINE
        } else {
            PIANO_ROUTINE_OUT
        };
        parts.push(name.trim_start_matches("--").into());
    }
    let implied = !parts.iter().any(|p| p == "legacy-fx-ports");
    if opts.reverb_call_rate != implied {
        let name = if opts.reverb_call_rate {
            CALL_RATE
        } else {
            CALL_RATE_OUT
        };
        parts.push(name.trim_start_matches("--").into());
    }
    let implied = !parts.iter().any(|p| p == "legacy-fx-ports");
    if opts.reverb_ring_words != implied {
        let name = if opts.reverb_ring_words {
            OPT_IN
        } else {
            OPT_OUT
        };
        parts.push(name.trim_start_matches("--").into());
    }
    if opts.reverb_f32 != implied {
        let name = if opts.reverb_f32 { F32 } else { F32_OUT };
        parts.push(name.trim_start_matches("--").into());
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

    fn all_chains(e: &Stage4Engine, on: bool) -> bool {
        e.fx_chains
            .iter()
            .all(|c| c.firmware_fx.reverb_ring_words == on)
    }

    #[test]
    fn on_in_the_default_and_a_new_engine_and_off_in_the_older_sets() {
        for set in [FirmwareFx::DEFAULT, FirmwareFx::ALL] {
            assert!(set.reverb_ring_words);
        }
        for set in [FirmwareFx::OFF, FirmwareFx::LEGACY, FirmwareFx::PRE_PARITY] {
            assert!(!set.reverb_ring_words);
        }
        const { assert!(!FirmwareFx::DEFAULT.reverb_sharc_bounds) };
        assert!(all_chains(&Stage4Engine::new(48_000.0), true));
        assert_eq!(parse(&[]).summary(), "defaults");
        assert!(!FirmwareOptions::legacy_all().fx.reverb_ring_words);
        assert!(!parse(&["--legacy-all"]).fx.reverb_ring_words);
        assert!(!parse(&["--legacy-fx-ports"]).fx.reverb_ring_words);
    }

    #[test]
    fn f32_reverb_is_the_default_and_its_opt_out_restores_the_40_bits() {
        let all =
            |e: &Stage4Engine, on: bool| e.fx_chains.iter().all(|c| c.firmware_fx.reverb_f32 == on);
        assert!(all(&Stage4Engine::new(48_000.0), true));
        assert!(parse(&[]).fx.reverb_f32);
        for args in ["--legacy-all", "--legacy-fx-ports"] {
            assert!(!parse(&[args]).fx.reverb_f32, "{args}");
        }
        for args in [&[F32_OUT][..], &["--firmware-fx", F32, F32_OUT]] {
            let o = parse(args);
            assert!(!o.fx.reverb_f32);
            assert!(o.summary().contains("legacy-reverb-f32"), "{}", o.summary());
            let mut e = Stage4Engine::new(48_000.0);
            e.reserve_audio_stages();
            o.apply_to(&mut e);
            assert!(all(&e, false));
        }
    }

    #[test]
    fn the_call_rate_is_on_by_default_and_the_opt_out_reaches_every_chain() {
        assert!(FirmwareOptions::default().fx.reverb_call_rate);
        assert!(!parse(&["--legacy-all"]).fx.reverb_call_rate);
        assert!(!parse(&["--legacy-fx-ports"]).fx.reverb_call_rate);
        assert!(parse(&["--legacy-fx-ports", CALL_RATE]).fx.reverb_call_rate);
        let o = parse(&[CALL_RATE_OUT]);
        assert!(o.summary().contains("legacy-reverb-call-rate"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.fx_chains.iter().all(|c| c.firmware_fx.reverb_call_rate));
        o.apply_to(&mut e);
        assert!(e.fx_chains.iter().all(|c| !c.firmware_fx.reverb_call_rate));
    }

    #[test]
    fn the_piano_routine_is_on_by_default_and_has_an_opt_out() {
        let all = |e: &Stage4Engine, on: bool| {
            e.fx_chains
                .iter()
                .all(|c| c.firmware_fx.reverb_piano_routine == on)
        };
        assert!(FirmwareOptions::default().fx.reverb_piano_routine);
        assert!(all(&Stage4Engine::new(48_000.0), true));
        // the old opt-in spelling changes nothing
        assert_eq!(parse(&[PIANO_ROUTINE]).summary(), "defaults");
        for args in ["--legacy-all", "--legacy-fx-ports"] {
            assert!(!parse(&[args]).fx.reverb_piano_routine, "{args}");
        }
        let o = parse(&[PIANO_ROUTINE, PIANO_ROUTINE_OUT]);
        assert!(!o.fx.reverb_piano_routine);
        assert!(
            o.summary().contains("legacy-reverb-piano-routine"),
            "{}",
            o.summary()
        );
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(all(&e, false));
    }

    #[test]
    fn the_opt_out_switches_every_chain_off_and_names_itself() {
        for args in [&[OPT_OUT][..], &["--firmware-fx", OPT_IN, OPT_OUT]] {
            let o = parse(args);
            assert!(!o.fx.reverb_ring_words);
            assert!(
                o.summary().contains("legacy-reverb-ring-words"),
                "{}",
                o.summary()
            );
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert!(all_chains(&e, false));
        }
    }
}
