//! Command line check of `program_sweep`: a flag that nothing reads is an error, not a silent
//! default render. A sweep with a typo, or with a switch this tool does not wire, used to print
//! the default numbers under the name of the switch.
//!
//! Switches are not listed here: one is known when applying it changes one of the baseline option
//! sets, so a switch added to the flag appliers is accepted without a second edit.

use nord_core::render_opts::FirmwareOptions;

/// Flags of `program_sweep` that count something.
const COUNT_FLAGS: [&str; 3] = ["--frames", "--limit", "--skip"];

/// Flags that take a MIDI data byte.
const MIDI_FLAGS: [&str; 4] = ["--velocity", "--wheel", "--aftertouch", "--pedal"];

/// Switches that take `on|off` (on by default since D1314a, `--leslie-program-fields` opt-in).
pub(crate) const ON_OFF_FLAGS: [&str; 8] = [
    "--b3-percussion-gain",
    "--b3-percussion-envelope",
    "--vox-vibrato-program",
    "--pipe-key-click",
    "--leslie-program-fields",
    "--b3-percussion-weights",
    "--sample-voice-eq",
    "--sample-vel-filter",
];

/// Whether the tool reads `value` of the flag `name` as written; `None` for a switch. The rules
/// follow the readers: a number they cannot parse falls back to the default without a word, and
/// a MIDI byte above 127 is clamped. Only the `--notes` entries are trimmed there.
fn valid_value(name: &str, value: &str) -> Option<bool> {
    let midi = |v: &str| v.parse::<u8>().is_ok_and(|n| n <= 127);
    match name {
        "--only" => Some(true),
        n if ON_OFF_FLAGS.contains(&n) => {
            Some(nord_core::render_opts::parse_on_off(n, value).is_ok())
        }
        "--synth-p" => Some(value == "off" || nord_core::synth::PSpec::parse(value).is_ok()),
        "--notes" => Some(value.split(',').all(|v| midi(v.trim()))),
        "--every" => Some(value.parse::<usize>().is_ok_and(|n| n > 0)),
        n if COUNT_FLAGS.contains(&n) => Some(value.parse::<usize>().is_ok()),
        n if MIDI_FLAGS.contains(&n) => Some(midi(value)),
        _ => None,
    }
}

/// Checks `args` (everything after the backup path). `apply` is the tool's switch applier; `extra`
/// lists the switches that act outside it.
pub fn check_args(
    args: &[String],
    apply: impl Fn(&mut FirmwareOptions, &[String]),
    extra: &[&str],
) -> Result<(), String> {
    let baselines = [
        FirmwareOptions::default(),
        FirmwareOptions::firmware_all(),
        FirmwareOptions::legacy_all(),
    ];
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let name = arg.as_str();
        if valid_value(name, "").is_some() {
            let value = rest
                .next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("{name} needs a value"))?;
            if valid_value(name, value) != Some(true) {
                return Err(format!("{name}: invalid value {value:?}"));
            }
            continue;
        }
        let one = std::slice::from_ref(arg);
        let applied = |base: &FirmwareOptions, flags: &[String]| {
            let mut o = *base;
            apply(&mut o, flags);
            o
        };
        // The opt-out of a switch that is still opt-in changes no baseline: turn it on first.
        let opt_in = name
            .strip_prefix("--legacy-")
            .map(|x| applied(&baselines[0], &[format!("--{x}")]));
        let known = extra.contains(&name)
            || baselines
                .iter()
                .chain(&opt_in)
                .any(|base| applied(base, one) != *base);
        if !known {
            return Err(format!("unknown argument {name:?}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sweep_flags::apply_legacy_flags;

    fn check(a: &[&str]) -> Result<(), String> {
        let a: Vec<String> = a.iter().map(|s| (*s).to_string()).collect();
        check_args(&a, apply_legacy_flags, &["--legacy-1khz-tick"])
    }

    #[test]
    fn the_on_off_organ_switches_take_their_value() {
        for name in [
            "--b3-percussion-gain",
            "--b3-percussion-envelope",
            "--vox-vibrato-program",
            "--pipe-key-click",
        ] {
            check(&[name, "off"]).unwrap();
            check(&[name, "on"]).unwrap();
            assert!(check(&[name]).is_err(), "{name} needs a value");
            assert!(check(&[name, "maybe"]).is_err(), "{name}");
            let mut o = FirmwareOptions::default();
            apply_legacy_flags(&mut o, &[name.to_string(), "off".to_string()]);
            assert_ne!(o, FirmwareOptions::default(), "{name} off");
        }
    }

    #[test]
    fn every_flip_batch_2_opt_out_is_known() {
        for flag in [
            "--legacy-synth-vibrato-law",
            "--legacy-delay-loop-latency",
            "--legacy-mod2-unit-words",
            "--legacy-mod2-fw-rate",
        ] {
            check(&[flag]).unwrap_or_else(|e| panic!("{e}"));
        }
    }

    #[test]
    fn the_p_block_flag_takes_the_values_of_the_engine() {
        for ok in ["oracle-rows", "verified", "off"] {
            assert!(check(&["--synth-p", ok]).is_ok(), "{ok}");
        }
        assert!(check(&["--synth-p", "no-such-table"]).is_err());
        assert!(check(&["--synth-p"]).is_err());
    }

    #[test]
    fn known_flags_and_values_pass() {
        check(&[]).unwrap();
        check(&[
            "--frames",
            "24000",
            "--limit",
            "8",
            "--every",
            "48",
            "--skip",
            "0",
            "--only",
            "Pad",
            "--notes",
            "60,64,67",
            "--velocity",
            "100",
            "--wheel",
            "127",
            "--aftertouch",
            "0",
            "--pedal",
            "64",
            "--legacy-1khz-tick",
            "--no-arp-gate",
        ])
        .unwrap();
    }

    #[test]
    fn unknown_or_malformed_arguments_are_named() {
        for bad in ["--fx-reverb-ring-word", "--frame", "stray"] {
            let err = check(&["--legacy-morph", bad]).unwrap_err();
            assert!(err.contains(bad), "{err}");
        }
        assert!(check(&["--frames"]).unwrap_err().contains("--frames"));
        assert!(check(&["--only", "--legacy-morph"]).is_err());
        assert!(check(&["--frames", "2s"]).is_err());
        assert!(check(&["--notes", "60,x"]).is_err());
    }

    #[test]
    fn values_the_tool_would_replace_or_drop_are_rejected() {
        for (flag, value) in [
            ("--velocity", "300"),
            ("--velocity", "128"),
            ("--wheel", "300"),
            ("--aftertouch", " 1"),
            ("--pedal", "-1"),
            ("--notes", "60,300"),
            ("--notes", "60,"),
            ("--frames", " 24000"),
            ("--every", "0"),
        ] {
            let err = check(&[flag, value]).unwrap_err();
            assert!(err.contains(flag), "{err}");
        }
        check(&["--velocity", "127", "--notes", "0, 127", "--skip", "0"]).unwrap();
    }

    #[test]
    fn every_flag_the_applier_reads_is_accepted() {
        let source = include_str!("sweep_flags.rs");
        let code = source.split("#[cfg(test)]").next().unwrap();
        let flags: Vec<&str> = code
            .split("has(\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect();
        assert!(flags.len() > 40, "{}", flags.len());
        for flag in flags {
            check(&[flag]).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}
