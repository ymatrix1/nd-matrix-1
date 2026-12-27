//! The piano and organ level switches that move together (D1486): the piano
//! FX1 bus word with its receiver chain, the organ chain level law and its two operands. Against
//! the LLE each engine alone leaves the balance further off, so they are one set
//! (`docs/research/organ-optin-lle-validation.md` s4). Each has an opt-out, all covered by
//! `--legacy-all`.

use crate::organ::OutputLevel;
use crate::render_opts::FirmwareOptions;

/// ASSUMED: project defined spellings (no hardware counterpart), pinned by the tests below.
const PIANO_FX1_OPT_OUT: &str = "--legacy-piano-fx1";
/// ASSUMED: see [`PIANO_FX1_OPT_OUT`].
const PIANO_FX1_FRONT_OPT_OUT: &str = "--legacy-piano-fx1-front";
/// ASSUMED: see [`PIANO_FX1_OPT_OUT`]. `--organ-level default` does the same.
const ORGAN_LEVEL_OPT_OUT: &str = "--legacy-organ-level";
/// ASSUMED: see [`PIANO_FX1_OPT_OUT`].
const PIPE_VELOCITY_OPT_OUT: &str = "--legacy-pipe-velocity";
/// ASSUMED: see [`PIANO_FX1_OPT_OUT`].
const B3_SWELL_OPT_OUT: &str = "--legacy-b3-chain-swell";

impl FirmwareOptions {
    /// Applies the opt-outs (they win over presets and opt-in spellings). Public so
    /// `program_sweep` can apply them to both of its modes.
    pub fn apply_level_args(&mut self, args: &[String]) {
        let has = |name: &str| args.iter().any(|a| a == name);
        if has(PIANO_FX1_OPT_OUT) {
            self.piano_fx1 = false;
        }
        if has(PIANO_FX1_FRONT_OPT_OUT) {
            self.piano_fx1_front = false;
        }
        if has(ORGAN_LEVEL_OPT_OUT) {
            self.organ_level = OutputLevel::ModelDefault;
        }
        if has(PIPE_VELOCITY_OPT_OUT) {
            self.pipe_velocity = false;
        }
        if has(B3_SWELL_OPT_OUT) {
            self.b3_chain_swell = false;
        }
    }
}

/// Names each switch that is off the default, and another organ level with its value.
pub(crate) fn summarize(opts: &FirmwareOptions, parts: &mut Vec<String>) {
    let mut off = |on: bool, flag: &str| {
        if !on {
            parts.push(flag.trim_start_matches("--").into());
        }
    };
    off(opts.piano_fx1, PIANO_FX1_OPT_OUT);
    off(opts.piano_fx1_front, PIANO_FX1_FRONT_OPT_OUT);
    off(opts.pipe_velocity, PIPE_VELOCITY_OPT_OUT);
    off(opts.b3_chain_swell, B3_SWELL_OPT_OUT);
    match opts.organ_level {
        OutputLevel::Chain => {}
        OutputLevel::ModelDefault => {
            parts.push(ORGAN_LEVEL_OPT_OUT.trim_start_matches("--").into())
        }
        other => parts.push(format!("organ-level={other:?}")),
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

    /// FX1, its chain, the organ level law, the Pipe operand, the B3 swell.
    fn state(e: &Stage4Engine) -> [bool; 5] {
        let organs = [&e.organ_a, &e.organ_b];
        [
            e.firmware_piano_fx1,
            e.piano_a.receiver_chain_scale && e.piano_b.receiver_chain_scale,
            organs.iter().all(|o| o.output_level == OutputLevel::Chain),
            organs.iter().all(|o| o.firmware_pipe_velocity),
            organs.iter().all(|o| o.firmware_b3_chain_swell),
        ]
    }

    #[test]
    fn a_new_engine_and_the_default_options_have_the_set_on() {
        assert_eq!(state(&Stage4Engine::new(48_000.0)), [true; 5]);
        for o in [parse(&[]), parse(&["--firmware-all"])] {
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert_eq!(state(&e), [true; 5]);
        }
        assert_eq!(parse(&[]).summary(), "defaults");
    }

    #[test]
    fn each_opt_out_turns_its_own_switch_off_and_layer_init_keeps_it() {
        let cases: [(&str, [bool; 5]); 4] = [
            (PIANO_FX1_OPT_OUT, [false, false, true, true, true]),
            (ORGAN_LEVEL_OPT_OUT, [true, true, false, true, true]),
            (PIPE_VELOCITY_OPT_OUT, [true, true, true, false, true]),
            (B3_SWELL_OPT_OUT, [true, true, true, true, false]),
        ];
        for (flag, want) in cases {
            let o = parse(&[flag]);
            assert!(o.summary().contains(&flag[2..]), "{}", o.summary());
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert_eq!(state(&e), want, "{flag}");
            e.layer_init(LayerInitTarget::All);
            assert_eq!(state(&e), want, "Layer Init keeps {flag}");
            parse(&[]).apply_exact(&mut e);
            assert_eq!(state(&e), [true; 5], "{flag} reverts");
        }
    }

    #[test]
    fn legacy_all_turns_the_set_off() {
        let mut e = Stage4Engine::new(48_000.0);
        parse(&["--legacy-all"]).apply_to(&mut e);
        assert_eq!(state(&e), [false; 5]);
    }
}
