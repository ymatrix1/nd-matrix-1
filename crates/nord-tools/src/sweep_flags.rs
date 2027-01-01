//! Flags and controller messages of `program_sweep` (D166): `--legacy-arp`, `--legacy-morph`,
//! `--arp-fw-gate`, `--legacy-fx-rate` (D180), `--legacy-lp24` (D325), `--legacy-clean-drive` (D1208), `--legacy-synth-resonance` (D223), `--no-synth-ladder-law` (D276), `--legacy-synth-ladder-rate` / `--legacy-synth-osc-pre-filter` (D363), `--legacy-mod-fx-laws` (D380), `--pump-clock-law` (D365), `--legacy-chorus-ext40` (D1913), `--fx-compressor-response` (D362), `--fx-delay-ping-pong` (D486), `--legacy-delay-fb-filter` (D1152), `--legacy-reverb-ring-words` (D1330), `--legacy-synth-fw-env-law-ladder`, `--fx-mod1-rate-morph`, the D1314 opt-outs (`render_opts_ported.rs`) and the D1314b ones (`render_opts_verified.rs`), and the Mod Wheel / Control Pedal / aftertouch values sent before the notes.

use nord_core::midi::MidiEvent;
use nord_core::render::TimedEvent;
use nord_core::render_opts::FirmwareOptions;
use nord_core::synth::PSpec;

/// Controller messages sent before the notes: Mod Wheel (CC 1), the Control Pedal (CC 11) and
/// channel aftertouch, each only when its value is given.
pub fn controller_events(
    wheel: Option<u8>,
    aftertouch: Option<u8>,
    pedal: Option<u8>,
) -> Vec<TimedEvent> {
    let cc = |controller, value: u8| TimedEvent {
        frame: 0,
        event: MidiEvent::ControlChange {
            channel: 0,
            controller,
            value: value.min(127),
        },
    };
    let mut v = Vec::new();
    v.extend(wheel.map(|x| cc(1, x)));
    v.extend(pedal.map(|x| cc(11, x)));
    v.extend(aftertouch.map(|x| TimedEvent {
        frame: 0,
        event: MidiEvent::ChannelAftertouch {
            channel: 0,
            pressure: x.min(127),
        },
    }));
    v
}

/// `--legacy-arp` / `--legacy-morph` restore the pre-D166 arpeggiator walk and morph law;
/// `--no-arp-gate` turns the 2/3 gate (default since D168) off; `--legacy-arp` turns it off too.
pub fn apply_legacy_flags(o: &mut FirmwareOptions, args: &[String]) {
    let has = |name: &str| args.iter().any(|a| a == name);
    // the engine's parser reads it: `off`, a table name or five numbers
    if let Some(v) = args
        .iter()
        .position(|a| a == "--synth-p")
        .and_then(|i| args.get(i + 1))
    {
        o.synth_p = if v.eq_ignore_ascii_case("off") {
            None
        } else {
            PSpec::parse(v).ok().or(o.synth_p)
        };
    }
    if has("--legacy-output-limiter") {
        o.output_limiter = false;
    }
    if has("--legacy-midi-cc") {
        o.midi_cc = false;
    }
    if has("--legacy-master-volume-step") {
        o.master_volume_smooth = false;
    }
    if has("--synth-fm-unison") {
        o.synth_fm_unison = true;
    }
    if has("--synth-osc-ctrl-env-velocity") {
        o.synth_osc_ctrl_env_velocity = true;
    }
    if has("--synth-octave-limit") {
        o.synth_octave_limit = true;
    }
    if has("--synth-fw-cutoff") {
        o.synth_fw_cutoff = true;
    }
    if has("--synth-knob-words") {
        o.synth_knob_words = true;
    }
    if has("--synth-arp-range-law") {
        o.synth_arp_range_law = true;
    }
    o.synth_arp_step_law |= has("--synth-arp-step-law");
    o.synth_arp_late_key |= has("--synth-arp-late-key");
    if has("--legacy-synth-arp-late-key") {
        o.synth_arp_late_key = false;
    }
    if has("--synth-lfo-unipolar") {
        o.synth_lfo_unipolar = true;
    }
    if has("--synth-lfo-pitch-unipolar") {
        o.synth_lfo_pitch_unipolar = true;
    }
    if has("--synth-fw-lfo-gen") {
        o.synth_fw_lfo_gen = true;
    }
    if has("--synth-filter-drive") {
        o.synth_filter_drive = true;
    }
    o.synth_fw_osc_ctrl |= has("--synth-fw-osc-ctrl");
    o.synth_fw_voice_pool |= has("--synth-fw-voice-pool");
    if has("--synth-mono-return-law") {
        o.synth_mono_return_law = true;
    }
    if has("--synth-stage-unison") {
        o.synth_stage_unison = true;
    }
    if has("--synth-filter-2f") {
        o.synth_filter_2f = true;
    }
    if has("--synth-drive-filter-off") {
        o.synth_drive_filter_off = true;
    }
    if has("--synth-osc-stage-rate") {
        o.synth_osc_stage_rate = true;
    }
    if has("--synth-unison-sync") {
        o.synth_unison_sync = true;
    }
    if has("--synth-layer-pan") {
        o.synth_layer_pan = true;
    }
    if has("--legacy-synth-layer-pan") {
        o.synth_layer_pan = false;
    }
    if has("--synth-fw-shape") {
        o.synth_fw_shape = true;
    }
    if has("--synth-fw-rare-waves") {
        o.synth_fw_rare_waves = true;
    }
    if has("--arp-fw-gate") {
        o.arp_firmware_gate = true;
    }
    if has("--no-arp-gate") {
        o.arp_firmware_gate = false;
    }
    if has("--legacy-arp") {
        o.arp_firmware = false;
        o.arp_firmware_gate = false;
    }
    if has("--legacy-synth-arp-step-law") || has("--legacy-arp") {
        o.synth_arp_step_law = false;
    }
    if has("--legacy-morph") {
        o.firmware_morph = false;
    }
    // D180: the rate match is the default in both modes; `--legacy-fx-rate` turns it off in both.
    if has("--legacy-fx-rate") {
        o.fx_rate_match = false;
    }
    // D223: the firmware resonance position is the default in both modes; the legacy flag turns
    // it off in both.
    if has("--legacy-synth-resonance") {
        o.synth_fw_resonance = false;
    }
    // D322: the firmware Env To Pitch law is the default in both modes; the opt-out turns it off.
    if has("--legacy-synth-osc-env-morph") {
        o.synth_osc_env_morph = false;
    }
    // Opt-in: the linear osc envelope attack of the full machine (`synth-osc-env-attack.md`).
    if has("--synth-osc-env-linear-attack") {
        o.synth_osc_env_linear_attack = true;
    }
    // D276: the Ladder24 cutoff law is the default in both modes; the opt-out turns it off in both.
    if has("--no-synth-ladder-law") || has("--legacy-synth-ladder-law") {
        o.synth_ladder_law = false;
    }
    // Opt-in Boxxx corrections (oracle-backed, not default): the oracle envelope law and the
    // oracle white-noise row, switched on in both modes so the sweep can measure what they move.
    if has("--synth-fw-adr-law") {
        o.synth_fw_adr_law = true;
    }
    // Shoreline kick: the envelope law on Ladder24 layers is the default; the opt-out turns it
    // off in both modes.
    if has("--synth-fw-env-law-ladder") {
        o.synth_fw_env_law_ladder = true;
    }
    if has("--legacy-synth-fw-env-law-ladder") {
        o.synth_fw_env_law_ladder = false;
    }
    if has("--synth-ladder-oversample") {
        o.synth_ladder_oversample = true;
    }
    if has("--synth-noise-row-oracle") {
        o.synth_noise_row_oracle = true;
    }
    // D363: the exact Ladder24 pole and the 0.25 oscillator constant ahead of the filter are the
    // default in both modes (opt-in D336 / D340); the opt-outs turn them off in both. The old opt-in
    // spellings stay accepted.
    if has("--synth-ladder-rate") {
        o.synth_ladder_rate = true;
    }
    if has("--synth-osc-pre-filter") {
        o.synth_osc_pre_filter = true;
    }
    if has("--legacy-synth-ladder-rate") {
        o.synth_ladder_rate = false;
    }
    if has("--legacy-synth-osc-pre-filter") {
        o.synth_osc_pre_filter = false;
    }
    // D326: the firmware cutoff LFO law is the default in both modes; the opt-out turns it off in both.
    if has("--legacy-synth-lfo-law") || has("--no-synth-fw-lfo-law") {
        o.synth_fw_lfo_law = false;
    }
    // D327: the resonance pass smoother is the default in both modes; the opt-out turns it off in both.
    if has("--synth-pure-waves") {
        o.synth_pure_waves = true;
    }
    if has("--legacy-synth-pure-waves") {
        o.synth_pure_waves = false;
    }
    if has("--legacy-synth-res-smooth") {
        o.synth_res_smooth = false;
    }
    // D173: the default FX ports were PARITY and the firmware mode (every port on) was left alone;
    // since D410 the default is ALL as well, so the opt-out applies to both modes.
    if has("--legacy-fx-ports") && o.fx == nord_core::fx::FirmwareFx::DEFAULT {
        o.fx = nord_core::fx::FirmwareFx::PRE_PARITY;
    }
    // D325: the firmware LP24 / HP24 pair is the default in both modes; the opt-out turns it off in
    // both. After `--legacy-fx-ports`, whose `o.fx == DEFAULT` test the opt-out would otherwise fail.
    if has("--legacy-organ-sustain-pedal") {
        o.legacy_organ_sustain_pedal = true;
    }
    if has("--legacy-clean-drive") {
        o.fx.clean_drive = false;
    }
    if has("--legacy-lp24") {
        o.fx.lp24 = false;
    }
    // D380: the verified Mod 1 / Mod 2 laws are the default in both modes; the opt-out turns them
    // off in both (after `--legacy-fx-ports`, which sets the whole port set). `--mod-fx-laws` stays
    // accepted. The other two modulation FX paths of D365 are defaults too (D1314a, D1913).
    o.fx.mod_fx_laws |= has("--mod-fx-laws");
    if has("--legacy-mod-fx-laws") {
        o.fx.mod_fx_laws = false;
    }
    // D1152, D1314, D1314a: these switches are the default in both modes; an opt-out turns its
    // switch off in both (after `--legacy-fx-ports`). The old opt-in spellings stay accepted.
    o.apply_fx_flip_args(args);
    o.apply_flip_args(args);
    // the switches that opt out with a value; `check_args` has already refused a bad one
    let [gain, envelope, vox, pipe_click, leslie, weights, sample_eq, sample_vel] =
        crate::sweep_args::ON_OFF_FLAGS.map(|name| {
            args.windows(2)
                .find(|w| w[0] == name)
                .and_then(|w| nord_core::render_opts::parse_on_off(name, &w[1]).ok())
        });
    o.b3_percussion_gain = gain.or(o.b3_percussion_gain);
    o.b3_percussion_envelope = envelope.or(o.b3_percussion_envelope);
    o.vox_vibrato_program = vox.or(o.vox_vibrato_program);
    o.pipe_key_click = pipe_click.or(o.pipe_key_click);
    o.leslie_program_fields = leslie.or(o.leslie_program_fields);
    o.b3_percussion_weights = weights.or(o.b3_percussion_weights);
    o.sample_voice_eq = sample_eq.or(o.sample_voice_eq);
    o.sample_vel_filter = sample_vel.or(o.sample_vel_filter);
    o.apply_ported_args(args);
    o.fx.pump_clock_kbd_restart |= has("--pump-clock-kbd-restart");
    o.fx.compressor_limiter |= has("--fx-compressor-limiter");
    o.apply_reverb_words_args(args);
    o.apply_verified_args(args);
    o.apply_batch2_args(args);
    o.apply_level_args(args);
    o.fx.chorus_ext40 |= has("--chorus-ext40");
    if has("--legacy-chorus-ext40") {
        o.fx.chorus_ext40 = false;
    }
    // D410: the firmware reverb routines and the `kRvbAmt` laws are the default in both modes; the
    // opt-out restores the engine FDN reverb in both.
    if has("--legacy-reverb") || has("--engine-reverb") {
        o.fx.reverb = false;
        o.fx.reverb_mix = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn legacy_flags_turn_the_arp_and_morph_defaults_off_in_both_modes() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &args(&[]));
        assert!(o.arp_firmware && o.firmware_morph && o.arp_firmware_gate);
        apply_legacy_flags(&mut o, &args(&["--legacy-arp"]));
        assert!(!o.arp_firmware && o.firmware_morph);
        apply_legacy_flags(&mut o, &args(&["--legacy-morph"]));
        assert!(!o.firmware_morph);
    }

    #[test]
    fn pure_waves_are_the_default_in_both_modes_and_the_legacy_flag_turns_them_off() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.synth_pure_waves);
            apply_legacy_flags(&mut o, &args(&["--legacy-synth-pure-waves"]));
            assert!(!o.synth_pure_waves);
            apply_legacy_flags(&mut o, &args(&["--synth-pure-waves"]));
            assert!(o.synth_pure_waves);
        }
    }

    #[test]
    fn legacy_reverb_turns_the_two_reverb_ports_off_in_both_modes() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &args(&[]));
        assert!(o.fx.reverb && o.fx.reverb_mix, "on by default since D410");
        apply_legacy_flags(&mut o, &args(&["--legacy-reverb"]));
        assert!(!o.fx.reverb && !o.fx.reverb_mix && o.fx.delay_laws);
    }

    #[test]
    fn mod_fx_laws_are_the_default_in_both_modes_and_the_legacy_flag_turns_them_off() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(
                o.fx.mod_fx_laws
                    && o.fx.pump_clock_law
                    && !o.fx.pump_clock_kbd_restart
                    && o.fx.delay_loop_latency
                    && o.fx.chorus_ext40
                    && o.fx.delay_ping_pong
                    && o.fx.compressor_response
                    && o.fx.compressor_limiter
            );
            apply_legacy_flags(&mut o, &args(&["--legacy-mod-fx-laws"]));
            assert!(!o.fx.mod_fx_laws);
            apply_legacy_flags(&mut o, &args(&["--legacy-chorus-ext40"]));
            assert!(!o.fx.chorus_ext40);
            // the opt-in spellings stay accepted: they switch the mod FX laws and the 40 bit chorus
            // back on; the rest are on already
            apply_legacy_flags(
                &mut o,
                &args(&[
                    "--mod-fx-laws",
                    "--pump-clock-law",
                    "--pump-clock-kbd-restart",
                    "--fx-delay-loop-latency",
                    "--chorus-ext40",
                    "--fx-compressor-response",
                    "--fx-compressor-limiter",
                    "--fx-delay-ping-pong",
                    "--fx-mod1-rate-morph",
                ]),
            );
            assert!(
                o.fx.mod_fx_laws
                    && o.fx.pump_clock_law
                    && o.fx.pump_clock_kbd_restart
                    && o.fx.delay_loop_latency
                    && o.fx.chorus_ext40
                    && o.fx.compressor_response
                    && o.fx.compressor_limiter
                    && o.fx.delay_fb_filter
                    && o.fx.mod1_rate_morph
                    && o.fx.delay_ping_pong
            );
        }
        // with `--legacy-fx-ports` (which resets the port set) the opt-out still lands
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(
            &mut o,
            &args(&["--legacy-fx-ports", "--legacy-mod-fx-laws"]),
        );
        assert!(!o.fx.mod_fx_laws);
    }

    #[test]
    fn the_delay_filter_opt_out_turns_the_defaults_off_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.fx.delay_fb_filter && o.fx.delay_ping_pong);
            apply_legacy_flags(&mut o, &args(&["--legacy-delay-fb-filter"]));
            assert!(!o.fx.delay_fb_filter && o.fx.delay_ping_pong);
            apply_legacy_flags(&mut o, &args(&["--legacy-delay-ping-pong"]));
            assert!(!o.fx.delay_ping_pong);
        }
    }

    #[test]
    fn legacy_kick_flags_turn_the_d363_defaults_off_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.synth_ladder_rate && o.synth_osc_pre_filter);
            apply_legacy_flags(&mut o, &args(&["--legacy-synth-ladder-rate"]));
            assert!(!o.synth_ladder_rate && o.synth_osc_pre_filter);
            apply_legacy_flags(&mut o, &args(&["--legacy-synth-osc-pre-filter"]));
            assert!(!o.synth_osc_pre_filter);
            // the old opt-in spellings switch them back on
            apply_legacy_flags(
                &mut o,
                &args(&["--synth-ladder-rate", "--synth-osc-pre-filter"]),
            );
            assert!(o.synth_ladder_rate && o.synth_osc_pre_filter);
        }
    }

    #[test]
    fn legacy_fx_ports_restores_the_d163_ports_in_both_modes() {
        use nord_core::fx::FirmwareFx;
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &args(&[]));
        assert_eq!(o.fx, FirmwareFx::DEFAULT);
        apply_legacy_flags(&mut o, &args(&["--legacy-fx-ports"]));
        assert_eq!(o.fx, FirmwareFx::PRE_PARITY);
        let mut fw = FirmwareOptions::firmware_all();
        apply_legacy_flags(&mut fw, &args(&["--legacy-fx-ports"]));
        assert_eq!(fw.fx, FirmwareFx::PRE_PARITY, "D410: DEFAULT == ALL");
    }

    #[test]
    fn legacy_lp24_turns_the_d325_default_off_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            assert!(o.fx.lp24);
            apply_legacy_flags(&mut o, &args(&["--legacy-lp24"]));
            assert!(!o.fx.lp24 && o.fx.eq);
        }
        // Together with `--legacy-fx-ports` both apply (the ports test runs first).
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &args(&["--legacy-lp24", "--legacy-fx-ports"]));
        assert_eq!(o.fx, nord_core::fx::FirmwareFx::PRE_PARITY);
    }

    #[test]
    fn legacy_synth_resonance_turns_the_d223_default_off_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.synth_fw_resonance);
            apply_legacy_flags(&mut o, &args(&["--legacy-synth-resonance"]));
            assert!(!o.synth_fw_resonance);
        }
    }

    #[test]
    fn legacy_synth_osc_env_morph_turns_the_d321_default_off_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.synth_osc_env_morph);
            apply_legacy_flags(&mut o, &args(&["--legacy-synth-osc-env-morph"]));
            assert!(!o.synth_osc_env_morph);
        }
    }

    #[test]
    fn legacy_synth_lfo_law_turns_the_d326_default_off_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.synth_fw_lfo_law);
            apply_legacy_flags(&mut o, &args(&["--legacy-synth-lfo-law"]));
            assert!(!o.synth_fw_lfo_law);
        }
    }

    #[test]
    fn no_synth_ladder_law_turns_the_d276_default_off_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.synth_ladder_law);
            apply_legacy_flags(&mut o, &args(&["--no-synth-ladder-law"]));
            assert!(!o.synth_ladder_law);
        }
    }

    #[test]
    fn boxxx_correction_flags_are_off_by_default_and_turn_on_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(!o.synth_fw_adr_law && !o.synth_noise_row_oracle);
            apply_legacy_flags(&mut o, &args(&["--synth-fw-adr-law"]));
            assert!(o.synth_fw_adr_law && !o.synth_noise_row_oracle);
            apply_legacy_flags(&mut o, &args(&["--synth-noise-row-oracle"]));
            assert!(o.synth_noise_row_oracle);
        }
    }

    #[test]
    fn env_law_ladder_is_on_by_default_and_the_opt_out_works_in_both_modes() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.synth_fw_env_law_ladder);
            apply_legacy_flags(&mut o, &args(&["--legacy-synth-fw-env-law-ladder"]));
            assert!(!o.synth_fw_env_law_ladder);
        }
    }

    #[test]
    fn legacy_fx_rate_turns_the_rate_match_off_in_both_modes_and_is_on_by_default() {
        for mut o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            apply_legacy_flags(&mut o, &args(&[]));
            assert!(o.fx_rate_match);
            apply_legacy_flags(&mut o, &args(&["--legacy-fx-rate"]));
            assert!(!o.fx_rate_match);
        }
    }

    #[test]
    fn the_gate_is_default_no_arp_gate_opts_out_and_legacy_arp_wins() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &args(&["--no-arp-gate"]));
        assert!(o.arp_firmware && !o.arp_firmware_gate);
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &args(&["--arp-fw-gate"]));
        assert!(o.arp_firmware && o.arp_firmware_gate);
        apply_legacy_flags(&mut o, &args(&["--arp-fw-gate", "--legacy-arp"]));
        assert!(!o.arp_firmware && !o.arp_firmware_gate);
    }

    #[test]
    fn controller_events_send_only_the_given_controllers() {
        assert!(controller_events(None, None, None).is_empty());
        let ev = controller_events(Some(127), Some(64), Some(200));
        assert_eq!(ev.len(), 3);
        assert!(ev.iter().all(|e| e.frame == 0));
        assert!(matches!(
            ev[0].event,
            MidiEvent::ControlChange {
                controller: 1,
                value: 127,
                ..
            }
        ));
        assert!(matches!(
            ev[1].event,
            MidiEvent::ControlChange {
                controller: 11,
                value: 127,
                ..
            }
        ));
        assert!(matches!(
            ev[2].event,
            MidiEvent::ChannelAftertouch { pressure: 64, .. }
        ));
    }

    #[test]
    fn the_fw_cutoff_flag_is_opt_in() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(!o.synth_fw_cutoff);
        apply_legacy_flags(&mut o, &["--synth-fw-cutoff".to_string()]);
        assert!(o.synth_fw_cutoff);
    }

    #[test]
    fn the_knob_words_are_on_and_the_legacy_flag_turns_them_off() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_knob_words);
        apply_legacy_flags(&mut o, &["--legacy-synth-knob-words".to_string()]);
        assert!(!o.synth_knob_words);
    }

    #[test]
    fn the_percussion_key_weights_can_be_switched_off() {
        let mut o = FirmwareOptions::default();
        let a = args(&["--b3-percussion-weights", "off"]);
        apply_legacy_flags(&mut o, &a);
        assert_eq!(o.b3_percussion_weights, Some(false));
        assert!(crate::sweep_args::check_args(&a, apply_legacy_flags, &[]).is_ok());
    }

    #[test]
    fn the_osc_ctrl_env_velocity_flag_is_on_by_default_and_has_a_legacy_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_osc_ctrl_env_velocity);
        apply_legacy_flags(
            &mut o,
            &["--legacy-synth-osc-ctrl-env-velocity".to_string()],
        );
        assert!(!o.synth_osc_ctrl_env_velocity);
    }

    #[test]
    fn the_filter_drive_flag_is_on_by_default_and_has_a_legacy_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_filter_drive);
        apply_legacy_flags(&mut o, &["--legacy-synth-filter-drive".to_string()]);
        assert!(!o.synth_filter_drive);
    }

    #[test]
    fn the_vibrato_law_flag_is_on_by_default_and_has_a_legacy_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_vibrato_law);
        apply_legacy_flags(&mut o, &["--legacy-synth-vibrato-law".to_string()]);
        assert!(!o.synth_vibrato_law);
    }

    #[test]
    fn the_mono_return_law_flag_is_on_by_default_and_has_a_legacy_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_mono_return_law);
        apply_legacy_flags(&mut o, &["--legacy-synth-mono-return-law".to_string()]);
        assert!(!o.synth_mono_return_law);
    }

    #[test]
    fn the_linear_osc_env_attack_flag_is_opt_in() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(!o.synth_osc_env_linear_attack);
        apply_legacy_flags(&mut o, &["--synth-osc-env-linear-attack".to_string()]);
        assert!(o.synth_osc_env_linear_attack);
    }

    #[test]
    fn the_firmware_shape_flag_is_opt_in() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(!o.synth_fw_shape);
        apply_legacy_flags(&mut o, &["--synth-fw-shape".to_string()]);
        assert!(o.synth_fw_shape);
        apply_legacy_flags(&mut o, &["--synth-fw-rare-waves".to_string()]);
        assert!(o.synth_fw_rare_waves);
    }

    #[test]
    fn the_firmware_osc_ctrl_flag_is_on_by_default_and_has_a_legacy_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_fw_osc_ctrl);
        apply_legacy_flags(&mut o, &["--legacy-synth-fw-osc-ctrl".to_string()]);
        assert!(!o.synth_fw_osc_ctrl);
    }

    #[test]
    fn the_layer_pan_has_an_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_layer_pan);
        apply_legacy_flags(&mut o, &["--legacy-synth-layer-pan".to_string()]);
        assert!(!o.synth_layer_pan);
        apply_legacy_flags(&mut o, &["--synth-layer-pan".to_string()]);
        assert!(o.synth_layer_pan);
    }

    #[test]
    fn the_unison_sync_flag_is_opt_in() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(!o.synth_unison_sync);
        apply_legacy_flags(&mut o, &["--synth-unison-sync".to_string()]);
        assert!(o.synth_unison_sync);
    }

    #[test]
    fn the_stage_unison_flag_is_opt_in() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(!o.synth_stage_unison);
        apply_legacy_flags(&mut o, &["--synth-stage-unison".to_string()]);
        assert!(o.synth_stage_unison);
    }

    #[test]
    fn the_firmware_lfo_generator_has_an_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_fw_lfo_gen);
        apply_legacy_flags(&mut o, &["--legacy-synth-fw-lfo-gen".to_string()]);
        assert!(!o.synth_fw_lfo_gen);
        apply_legacy_flags(&mut o, &["--synth-fw-lfo-gen".to_string()]);
        assert!(o.synth_fw_lfo_gen);
    }

    #[test]
    fn the_unipolar_lfo_flag_is_on_by_default_and_has_a_legacy_opt_out() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_lfo_unipolar);
        apply_legacy_flags(&mut o, &["--legacy-synth-lfo-unipolar".to_string()]);
        assert!(!o.synth_lfo_unipolar);
    }

    #[test]
    fn the_ported_switches_are_on_in_both_modes_and_each_opt_out_applies_to_both() {
        let state = |o: &FirmwareOptions| {
            [
                o.fx.mod_call_rate,
                o.fx.delay_fb_unit_rate,
                o.fx.eq_unit_calls,
                o.fx.reverb_ring_words,
                o.fx.reverb_call_rate,
                o.fx.reverb_piano_routine,
                o.fx.compressor_response,
                o.synth_glide_law,
                o.synth_arp_accent_law,
                o.synth_fixed_osc_ctrl,
                o.synth_sustain_pedal,
            ]
        };
        let opt_outs = [
            "--legacy-mod-call-rate",
            "--legacy-delay-fb-rate",
            "--legacy-eq-unit-calls",
            "--legacy-reverb-ring-words",
            "--legacy-reverb-call-rate",
            "--legacy-reverb-piano-routine",
            "--legacy-compressor-response",
            "--legacy-glide-law",
            "--legacy-arp-accent-law",
            "--legacy-fixed-osc-ctrl",
            "--legacy-synth-sustain-pedal",
        ];
        for mode in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            for (i, flag) in opt_outs.iter().enumerate() {
                let mut o = mode;
                apply_legacy_flags(&mut o, &[]);
                assert_eq!(state(&o), [true; 11]);
                apply_legacy_flags(&mut o, &args(&[flag]));
                let mut want = [true; 11];
                want[i] = false;
                assert_eq!(state(&o), want, "{flag}");
            }
        }
    }

    #[test]
    fn the_arp_range_law_is_on_and_the_legacy_flag_turns_it_off() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_arp_range_law);
        apply_legacy_flags(&mut o, &["--legacy-synth-arp-range-law".to_string()]);
        assert!(!o.synth_arp_range_law);
    }

    #[test]
    fn the_arp_step_law_is_the_default_with_two_opt_outs() {
        for flag in ["--legacy-synth-arp-step-law", "--legacy-arp"] {
            let mut o = FirmwareOptions::default();
            apply_legacy_flags(&mut o, &[]);
            assert!(o.synth_arp_step_law);
            apply_legacy_flags(&mut o, &[flag.to_string()]);
            assert!(!o.synth_arp_step_law, "{flag}");
        }
    }

    #[test]
    fn the_fm_unison_flag_is_opt_in() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(!o.synth_fm_unison);
        apply_legacy_flags(&mut o, &["--synth-fm-unison".to_string()]);
        assert!(o.synth_fm_unison);
    }

    #[test]
    fn the_octave_limit_flag_is_opt_in() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(!o.synth_octave_limit);
        apply_legacy_flags(&mut o, &["--synth-octave-limit".to_string()]);
        assert!(o.synth_octave_limit);
    }

    #[test]
    fn the_late_key_is_the_default_and_the_legacy_flag_turns_it_off() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_arp_late_key);
        apply_legacy_flags(&mut o, &["--legacy-synth-arp-late-key".to_string()]);
        assert!(!o.synth_arp_late_key);
    }

    #[test]
    fn the_voice_pool_is_the_default_and_the_legacy_flag_turns_it_off() {
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &[]);
        assert!(o.synth_fw_voice_pool);
        apply_legacy_flags(&mut o, &["--legacy-synth-voice-pool".to_string()]);
        assert!(!o.synth_fw_voice_pool);
    }

    #[test]
    fn the_p_block_flag_reaches_the_options() {
        let args = ["--synth-p", "oracle-rows"].map(String::from);
        let mut o = FirmwareOptions::default();
        apply_legacy_flags(&mut o, &args);
        assert_eq!(o.synth_p, PSpec::parse("oracle-rows").ok());
        apply_legacy_flags(&mut o, &["--synth-p".to_string(), "off".to_string()]);
        assert_eq!(o.synth_p, None);
    }
    #[test]
    fn the_pitch_stick_opt_outs_reach_the_sweep() {
        for flag in ["--legacy-program-performance", "--legacy-synth-pstick-law"] {
            let mut o = FirmwareOptions::default();
            apply_legacy_flags(&mut o, &[flag.to_string()]);
            assert_ne!(o, FirmwareOptions::default(), "{flag}");
        }
    }
}
