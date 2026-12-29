//! The firmware ports that joined the engine default together (D1314): the Mod 1 / Mod 2 call
//! rate, the delay filter corners at the unit rate, the 4-frame
//! tone stack of the synth units, the glide speed, the arpeggiator accent, the fixed Osc Ctrl of WAVE / PURE pulse sounds, the synth layers' SUSTPED
//! bit, the Vox key queue and the compressor's Fast words (D1288), and the synth units' `LP24` /
//! `HP24` rate (D1761). Each has a `--legacy-*` opt-out, covered by
//! `--legacy-all`; the old opt-in spellings stay accepted. The multi-tap reverb pointer words
//! are in `render_opts_reverb.rs` (D1330).

use crate::fx::FirmwareFx;
use crate::render_opts::FirmwareOptions;

/// The value of one switch in `FirmwareOptions`.
type Field = fn(&mut FirmwareOptions) -> &mut bool;

/// One switch of this batch with a plain on / off value.
struct Ported {
    opt_in: &'static str,
    opt_out: &'static str,
    field: Field,
}

/// The FX switches. `--legacy-fx-ports` implies them off, like the other FX ports.
///
/// ASSUMED: the flag spellings are project-defined (no hardware counterpart); the tests below pin
/// them. The evidence of each switch is on its field in [`FirmwareFx`].
const FX: [Ported; 11] = [
    Ported {
        opt_in: "--lp24-unit-rate",
        opt_out: "--legacy-lp24-unit-rate",
        field: |o| &mut o.fx.lp24_unit_rate,
    },
    Ported {
        opt_in: "--fx-mod-call-rate",
        opt_out: "--legacy-mod-call-rate",
        field: |o| &mut o.fx.mod_call_rate,
    },
    Ported {
        opt_in: "--fx-delay-fb-rate",
        opt_out: "--legacy-delay-fb-rate",
        field: |o| &mut o.fx.delay_fb_unit_rate,
    },
    Ported {
        opt_in: "--eq-unit-calls",
        opt_out: "--legacy-eq-unit-calls",
        field: |o| &mut o.fx.eq_unit_calls,
    },
    Ported {
        opt_in: "--fx-compressor-response",
        opt_out: "--legacy-compressor-response",
        field: |o| &mut o.fx.compressor_response,
    },
    Ported {
        opt_in: "--fx-compressor-call-rate",
        opt_out: "--legacy-compressor-call-rate",
        field: |o| &mut o.fx.compressor_call_rate,
    },
    Ported {
        opt_in: "--fx-delay-fb-chorus",
        opt_out: "--legacy-delay-fb-chorus",
        field: |o| &mut o.fx.delay_fb_chorus,
    },
    Ported {
        opt_in: "--fx-delay-fb-vibe",
        opt_out: "--legacy-delay-fb-vibe",
        field: |o| &mut o.fx.delay_fb_vibe,
    },
    Ported {
        opt_in: "--fx-delay-fb-space",
        opt_out: "--legacy-delay-fb-space",
        field: |o| &mut o.fx.delay_fb_space,
    },
    Ported {
        opt_in: "--fx-delay-fb-ens",
        opt_out: "--legacy-delay-fb-ens",
        field: |o| &mut o.fx.delay_fb_ens,
    },
    Ported {
        opt_in: "--fx-delay-fb-flam",
        opt_out: "--legacy-delay-fb-flam",
        field: |o| &mut o.fx.delay_fb_flam,
    },
];

/// The synth switches, ASSUMED spellings as for [`FX`].
const SYNTH: [Ported; 5] = [
    Ported {
        opt_in: "--synth-glide-law",
        opt_out: "--legacy-glide-law",
        field: |o| &mut o.synth_glide_law,
    },
    Ported {
        opt_in: "--synth-arp-accent-law",
        opt_out: "--legacy-arp-accent-law",
        field: |o| &mut o.synth_arp_accent_law,
    },
    Ported {
        opt_in: "--synth-fixed-osc-ctrl",
        opt_out: "--legacy-fixed-osc-ctrl",
        field: |o| &mut o.synth_fixed_osc_ctrl,
    },
    Ported {
        opt_in: "--synth-sustain-pedal",
        opt_out: "--legacy-synth-sustain-pedal",
        field: |o| &mut o.synth_sustain_pedal,
    },
    Ported {
        opt_in: "--synth-gate-pattern-start",
        opt_out: "--legacy-gate-pattern-start",
        field: |o| &mut o.synth_gate_pattern_start,
    },
];

/// ASSUMED: the opt-out spelling of the Vox key queue; `--vox-key-queue off` does the same.
const VOX_QUEUE_OPT_OUT: &str = "--legacy-vox-key-queue";

impl FirmwareOptions {
    /// Applies the opt-in spellings, then the opt-outs (which win). Public so `program_sweep` can
    /// apply them to both of its modes.
    pub fn apply_ported_args(&mut self, args: &[String]) {
        let has = |name: &str| args.iter().any(|a| a == name);
        for p in FX.iter().chain(&SYNTH) {
            let on = (p.field)(self);
            *on |= has(p.opt_in);
            if has(p.opt_out) {
                *on = false;
            }
        }
        if has(VOX_QUEUE_OPT_OUT) {
            self.vox_key_queue = Some(false);
        }
    }
}

/// Writes the FX switches of `opts` to a chain, off included (`merge_on` only switches on).
pub(crate) fn write(opts: &FirmwareFx, chain: &mut FirmwareFx) {
    chain.lp24_unit_rate = opts.lp24_unit_rate;
    chain.mod_call_rate = opts.mod_call_rate;
    chain.delay_fb_unit_rate = opts.delay_fb_unit_rate;
    chain.eq_unit_calls = opts.eq_unit_calls;
    chain.compressor_response = opts.compressor_response;
    chain.compressor_call_rate = opts.compressor_call_rate;
    chain.delay_fb_chorus = opts.delay_fb_chorus;
    chain.delay_fb_vibe = opts.delay_fb_vibe;
    chain.delay_fb_space = opts.delay_fb_space;
    chain.delay_fb_ens = opts.delay_fb_ens;
    chain.delay_fb_flam = opts.delay_fb_flam;
}

/// Names the switches that differ from what `parts` implies: the synth ones are on unless named,
/// the FX ones follow `legacy-fx-ports` (off there). The Vox key queue prints with the other
/// organ switches (`vox-key-queue=off`).
pub(crate) fn summarize(opts: &FirmwareOptions, parts: &mut Vec<String>) {
    let fx_implied = !parts.iter().any(|p| p == "legacy-fx-ports");
    let mut o = *opts;
    for (list, implied) in [(&FX[..], fx_implied), (&SYNTH[..], true)] {
        for p in list {
            let on = *(p.field)(&mut o);
            if on != implied {
                let name = if on { p.opt_in } else { p.opt_out };
                parts.push(name.trim_start_matches("--").into());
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
        // no `NS4_WAVE_TABLES`: with it the file backed switches are set and `summary` names them
        FirmwareOptions::from_args_with_env(&a, None).unwrap()
    }

    fn values(o: &FirmwareOptions) -> Vec<bool> {
        let mut o = *o;
        FX.iter()
            .chain(&SYNTH)
            .map(|p| *(p.field)(&mut o))
            .collect()
    }

    /// The state of the seventeen switches on an engine: eleven FX, four synth, the Vox queue, the gate start.
    fn engine_state(e: &Stage4Engine) -> Vec<bool> {
        let fx = |f: fn(&FirmwareFx) -> bool| e.fx_chains.iter().all(|c| f(&c.firmware_fx));
        let synth = |f: fn(&crate::synth::SynthLayer) -> bool| {
            [&e.synth_a, &e.synth_b, &e.synth_c].iter().all(|s| f(s))
        };
        vec![
            fx(|f| f.lp24_unit_rate),
            fx(|f| f.mod_call_rate),
            fx(|f| f.delay_fb_unit_rate),
            fx(|f| f.eq_unit_calls),
            fx(|f| f.compressor_response),
            fx(|f| f.compressor_call_rate),
            fx(|f| f.delay_fb_chorus),
            fx(|f| f.delay_fb_vibe),
            fx(|f| f.delay_fb_space),
            fx(|f| f.delay_fb_ens),
            fx(|f| f.delay_fb_flam),
            synth(|s| s.glide_law),
            synth(|s| s.arp_accent_law),
            synth(|s| s.osc_ctrl_fixed),
            e.synth_sustain_program && e.pedals.sustped[4..7] == [true; 3],
            e.organ_a.vox_key_queue() && e.organ_b.vox_key_queue(),
            synth(|s| s.gate_pattern_start),
        ]
    }

    #[test]
    fn a_new_engine_and_the_default_options_have_every_switch_on() {
        assert_eq!(engine_state(&Stage4Engine::new(48_000.0)), [true; 17]);
        for o in [parse(&[]), parse(&["--firmware-all"])] {
            assert_eq!(values(&o), [true; 16]);
            assert_eq!(o.vox_key_queue, None, "the engine default");
        }
        assert_eq!(parse(&[]).summary(), "defaults");
        let mut e = Stage4Engine::new(48_000.0);
        parse(&[]).apply_to(&mut e);
        assert_eq!(engine_state(&e), [true; 17]);
    }

    /// What a readable OS update file turns on is named, so a run can be told from one without it.
    #[test]
    fn the_summary_names_the_file_backed_switches_when_they_are_set() {
        let o = FirmwareOptions {
            b3_wheel_law: Some(true),
            b3_key_weights: Some(true),
            b3_percussion_weights: Some(true),
            pipe2_wave: Some(true),
            ..parse(&[])
        };
        let s = o.summary();
        for name in [
            "b3-wheel-law=on",
            "b3-key-weights=on",
            "b3-percussion-weights=on",
            "pipe2-wave=on",
        ] {
            assert!(s.contains(name), "{s}");
        }
        assert_eq!(parse(&[]).summary(), "defaults", "and nothing without them");
    }

    #[test]
    fn each_opt_out_turns_its_own_switch_off_and_names_itself() {
        let flags = [
            "--legacy-lp24-unit-rate",
            "--legacy-mod-call-rate",
            "--legacy-delay-fb-rate",
            "--legacy-eq-unit-calls",
            "--legacy-compressor-response",
            "--legacy-compressor-call-rate",
            "--legacy-delay-fb-chorus",
            "--legacy-delay-fb-vibe",
            "--legacy-delay-fb-space",
            "--legacy-delay-fb-ens",
            "--legacy-delay-fb-flam",
            "--legacy-glide-law",
            "--legacy-arp-accent-law",
            "--legacy-fixed-osc-ctrl",
            "--legacy-synth-sustain-pedal",
            "--legacy-gate-pattern-start",
        ];
        for (i, flag) in flags.iter().enumerate() {
            let o = parse(&[flag]);
            let want: Vec<bool> = (0..16).map(|k| k != i).collect();
            assert_eq!(values(&o), want, "{flag}");
            assert!(o.summary().contains(&flag[2..]), "{}", o.summary());
            // the opt-out wins over the preset and over the old opt-in spelling
            assert!(!values(&parse(&["--firmware-all", flag]))[i], "{flag}");
            // `engine_state` has the Vox queue before the last synth switch
            let at = if i == 15 { 16 } else { i };
            let mut e = Stage4Engine::new(48_000.0);
            o.apply_to(&mut e);
            assert!(!engine_state(&e)[at], "{flag}");
            assert_eq!(engine_state(&e).iter().filter(|on| !**on).count(), 1);
            parse(&[]).apply_exact(&mut e);
            assert_eq!(engine_state(&e), [true; 17], "{flag} reverts");
        }
    }

    #[test]
    fn the_vox_queue_opt_out_switches_both_layers_off_and_back() {
        let o = parse(&["--legacy-vox-key-queue"]);
        assert_eq!(o.vox_key_queue, Some(false));
        assert!(o.summary().contains("vox-key-queue=off"), "{}", o.summary());
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.organ_a.vox_key_queue() && !e.organ_b.vox_key_queue());
        parse(&[]).apply_exact(&mut e);
        assert!(e.organ_a.vox_key_queue() && e.organ_b.vox_key_queue());
    }

    #[test]
    fn legacy_all_covers_every_switch() {
        let o = parse(&["--legacy-all"]);
        assert_eq!(values(&o), [false; 16]);
        assert_eq!(o.vox_key_queue, Some(false));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert_eq!(engine_state(&e), [false; 17]);
        // the opt-in spellings still switch a port back on over the preset
        let o = parse(&["--legacy-all", "--synth-glide-law", "--eq-unit-calls"]);
        assert!(o.synth_glide_law && o.fx.eq_unit_calls && !o.fx.mod_call_rate);
    }

    #[test]
    fn legacy_fx_ports_drops_the_fx_switches_only() {
        let o = parse(&["--legacy-fx-ports"]);
        // the eleven FX switches off, the five synth ones on
        let want: Vec<bool> = (0..16).map(|k| k >= 11).collect();
        assert_eq!(values(&o), want);
        let s = o.summary();
        assert!(!s.contains("legacy-mod-call-rate"), "implied: {s}");
        let s = parse(&["--legacy-fx-ports", "--fx-mod-call-rate"]).summary();
        assert!(s.contains("fx-mod-call-rate"), "{s}");
    }

    #[test]
    fn layer_init_keeps_the_synth_opt_outs() {
        let mut e = Stage4Engine::new(48_000.0);
        parse(&[
            "--legacy-glide-law",
            "--legacy-arp-accent-law",
            "--legacy-fixed-osc-ctrl",
            "--legacy-synth-sustain-pedal",
            "--legacy-vox-key-queue",
            "--legacy-gate-pattern-start",
        ])
        .apply_to(&mut e);
        e.layer_init(crate::engine::LayerInitTarget::All);
        assert_eq!(engine_state(&e)[11..], [false; 6]);
    }
}
