//! Envelope, velocity, filter-bypass and keyboard-tracking tests of the synth layer.

use super::test_util::*;
use super::*;

#[test]
fn dedicated_filter_envelope_uses_adr_and_velocity() {
    let mut s = SynthLayer::legacy(48_000.0);
    s.filter_env_dedicated = true;
    s.filter_env_amount = 1.0;
    s.filter_env_attack_sec = 0.001;
    s.filter_env_decay_sec = 0.01;
    s.filter_env_vel_amount = 1.0;
    s.note_on(60, 127);
    render_n(&mut s, 4800);
    let hi = s.voices.iter().find(|v| v.active).unwrap();
    assert!(hi.fenv_attack_done);
    assert!(
        hi.fenv < 0.05,
        "decay should fall toward 0, got {}",
        hi.fenv
    );
    s.note_off(60);
    let before = s.voices.iter().find(|v| v.active).unwrap().fenv;
    render_n(&mut s, 100);
    let after = s.voices.iter().find(|v| v.active).unwrap().fenv;
    assert!(after <= before);
}

#[test]
fn filter_envelope_decay_follows_the_measured_time_constant() {
    // Laser-zap clip: displayed Decay 2.07 s, audible tau 0.38 s (0.18 x display).
    let mut s = SynthLayer::legacy(48_000.0);
    s.filter_env_dedicated = true;
    s.filter_env_amount = 0.74;
    s.filter_env_attack_sec = 0.0005;
    s.filter_env_decay_sec = 2.07;
    s.note_on(67, 127);
    render_n(&mut s, 48_000 / 2);
    let fenv = s.voices.iter().find(|v| v.active).unwrap().fenv;
    let want = (-(0.5 - 0.0005) / (2.07 * ENV_DECAY_TAU_FRACTION)).exp();
    assert!((fenv - want).abs() < 0.03, "fenv {fenv} want {want}");
    // 7.4 on the panel is a ~5.9 octave sweep at its start.
    let octaves = 0.74 * FILTER_ENV_OCTAVES;
    assert!((5.0..7.0).contains(&octaves));
}

#[test]
fn amp_velocity_zero_ignores_velocity_and_one_follows_it() {
    let run = |sens: f32, vel: u8| {
        let mut s = SynthLayer::legacy(48_000.0);
        s.amp_velocity = sens;
        s.note_on(60, vel);
        energy(&render_n(&mut s, 4000))
    };
    assert!((run(0.0, 20) - run(0.0, 127)).abs() < 1e-3);
    assert!(run(1.0, 20) < 0.2 * run(1.0, 127));
}

#[test]
fn filter_off_bypasses_a_closed_filter() {
    let run = |on: bool| {
        let mut s = SynthLayer::legacy(48_000.0);
        s.cutoff_hz = 40.0;
        s.filter_on = on;
        s.note_on(81, 100);
        energy(&render_n(&mut s, 4000))
    };
    assert!(run(false) > 10.0 * run(true));
}

#[test]
fn oscillator_envelope_modulates_pitch_or_osc_ctrl_only_when_amount_set() {
    let run = |amount: f32, to_pitch: bool| {
        let mut s = SynthLayer::legacy(48_000.0);
        s.osc_mode = SynthOscMode::Wavetable;
        s.osc_env_amount = amount;
        s.osc_env_to_pitch = to_pitch;
        s.osc_env_attack_sec = 0.001;
        s.osc_env_decay_sec = 0.2;
        s.note_on(60, 100);
        render_n(&mut s, 3000)
    };
    assert_eq!(run(0.0, false), run(0.0, true));
    assert_ne!(run(1.0, true), run(0.0, true));
    assert_ne!(run(1.0, false), run(0.0, false));
    assert!(run(-1.0, true).iter().all(|f| f[0].is_finite()));
}

#[test]
fn osc_envelope_decay_uses_the_same_time_constant_fraction() {
    // Pitch-blip clip: displayed Decay 100 ms, audible tau about 18 ms.
    let mut s = SynthLayer::legacy(48_000.0);
    s.osc_env_to_pitch = true;
    s.osc_env_amount = 1.0;
    s.osc_env_attack_sec = 0.0005;
    s.osc_env_decay_sec = 0.1;
    s.note_on(60, 100);
    render_n(&mut s, 480); // attack done (~10 ms)
    let at_start = s.voices.iter().find(|v| v.active).unwrap().oenv;
    render_n(&mut s, 864); // 18 ms more
    let after_18ms = s.voices.iter().find(|v| v.active).unwrap().oenv;
    let ratio = after_18ms / at_start;
    let want = (-0.018f32 / (0.1 * ENV_DECAY_TAU_FRACTION)).exp();
    assert!((ratio - want).abs() < 0.03, "ratio {ratio} want {want}");
}

#[test]
fn test_synth_kb_track_and_14hz_floor() {
    let mut s_track = SynthLayer::legacy(48_000.0);
    s_track.cutoff_hz = 220.0;
    s_track.kb_track = 3; // 1/1 octave tracking
    s_track.note_on(84, 120); // +2 octaves above C4 -> 4x cutoff -> brighter than low note
    let mut rms_high = 0.0f32;
    for _ in 0..512 {
        let [l, _] = s_track.render_frame();
        rms_high += l * l;
    }

    let mut s_notrack = SynthLayer::legacy(48_000.0);
    s_notrack.cutoff_hz = 220.0;
    s_notrack.kb_track = 0;
    s_notrack.note_on(84, 120);
    let mut rms_flat = 0.0f32;
    for _ in 0..512 {
        let [l, _] = s_notrack.render_frame();
        rms_flat += l * l;
    }
    assert!(
        rms_high > rms_flat * 1.5,
        "1/1 kb_track must open filter on C6 ({rms_high} vs {rms_flat})"
    );

    let mut flt = ZdfFilter::default();
    let out = flt.process(1.0, FilterModel::Lp24, 14.0, 0.0, 0.0, 48_000.0);
    assert!(out.is_finite());
}

#[test]
fn fw_pitch_decay_falls_to_the_note_like_the_full_machine() {
    let run = |fw: bool| {
        let mut s = SynthLayer::legacy(48_000.0);
        s.osc_env_to_pitch = true;
        s.osc_env_amount = 0.5;
        s.osc_env_fw_pitch = fw;
        s.osc_env_attack_sec = 0.001;
        s.osc_env_decay_sec = 0.05;
        s.note_on(60, 100);
        for _ in 0..48_000 {
            s.render_frame();
        }
        s.voices.iter().find(|v| v.active).unwrap().oenv
    };
    assert!(run(true) < 0.01, "{}", run(true));
    assert!(run(false) < 0.01, "legacy decays to 0");
}

#[test]
fn fw_pitch_decay_time_is_the_40_db_time_with_settled_rates() {
    let after_decay_time = |settled: bool| {
        let mut s = SynthLayer::legacy(48_000.0);
        s.osc_env_to_pitch = true;
        s.osc_env_fw_pitch = true;
        s.settled_rates = settled;
        s.osc_env_attack_sec = 0.0005;
        s.osc_env_decay_sec = 0.5;
        s.note_on(60, 100);
        for _ in 0..24_000 {
            s.render_frame();
        }
        s.voices.iter().find(|v| v.active).unwrap().oenv
    };
    // 40 dB down at the displayed time (a few attack samples shift it slightly)
    let settled = after_decay_time(true);
    assert!((settled - 0.01).abs() < 0.001, "{settled}");
    assert!(
        after_decay_time(false) < 0.006,
        "the fitted tau falls faster"
    );
}

/// Settled pitch factor of a voice with `osc_env_velocity` on: `v.oenv` is 1.0 (no decay), so the
/// excursion is `48 * word * G / 128` semitones.
fn fw_pitch_vel_semitones(velocity: u8) -> f32 {
    let mut s = SynthLayer::legacy(48_000.0);
    s.osc_env_to_pitch = true;
    s.osc_env_velocity = true;
    s.osc_env_amount = 0.5;
    s.osc_env_fw_pitch = true;
    s.osc_env_attack_sec = 0.0005;
    s.osc_env_decay_sec = 60.0;
    s.note_on(60, velocity);
    for _ in 0..4800 {
        s.render_frame();
    }
    let v = s.voices.iter().find(|v| v.active).unwrap();
    let g =
        crate::synth::fw_velocity::filter_factor(crate::synth::fw_velocity::key_byte(v.velocity));
    crate::synth_osc_env_word::osc_env_pitch_semitones(0.5 * 60.0, v.oenv * g)
}

#[test]
fn fw_pitch_velocity_scales_by_g_over_128_like_the_oracle() {
    // VERIFIED (D222): oracle Wooden Queen, key byte g 0 / 16 / 32 / 64 / 98 / 127 gives
    // 0 / 2.76 / 5.52 / 11.03 / 16.9 / 22.07 st = `22.07 G / 128` (G = 128 at g = 127). The
    // render path is checked against that series in `rendered_pitch_velocity_follows_the_oracle_series`.
    let top = fw_pitch_vel_semitones(127);
    assert!(top > 1.0);
    let g = |vel: u8| {
        crate::synth::fw_velocity::effective_g(crate::synth::key_velocity::key_velocity_g(vel))
            as f32
    };
    for vel in [1u8, 40, 64, 100] {
        let want = top * g(vel) / 128.0;
        assert!(
            (fw_pitch_vel_semitones(vel) - want).abs() < 0.02 * top,
            "vel {vel}"
        );
    }
    assert!(fw_pitch_vel_semitones(1) < 0.01 * top, "g = 0 is silent");
}

/// Amp level of one strike of amp knobs 11 / 21 / 26 (the forum patch of
/// `docs/research/synth-adr-sustain-consumer.md` section 6), in dB after `ms`, velocity 100.
fn forum_amp_db(settled: bool, fw_adr_law: bool, ms: &[usize]) -> Vec<f32> {
    let mut s = SynthLayer::new(48_000.0);
    s.strip_knobs = Some(StripKnobs {
        amp: EnvKnobs {
            attack: 11,
            decay: 21,
            release: 26,
        },
        filter: EnvKnobs::default(),
    });
    s.sustain_level = 0.0; // the decoder's value for a decay below Hold
    s.settled_rates = settled;
    s.fw_adr_law = fw_adr_law;
    s.note_on(71, 100);
    let mut done = 0;
    ms.iter()
        .map(|&at| {
            render_n(&mut s, at * 48 - done);
            done = at * 48;
            let level = s
                .voices
                .iter()
                .find(|v| v.active)
                .map_or(0.0, |v| v.amp_env);
            20.0 * level.max(1e-9).log10()
        })
        .collect()
}

#[test]
fn a_short_decay_fades_within_one_arpeggio_step() {
    // A key held past the 2/3 gate of a 117 ms step: no plateau under any of the three laws.
    for (settled, fw_adr_law, expect) in [
        (false, false, [-28.0, -54.0, -79.0]),
        (true, false, [-16.0, -31.0, -46.0]),
        (false, true, [-1.0, -16.0, -31.0]),
    ] {
        let got = forum_amp_db(settled, fw_adr_law, &[20, 35, 50]);
        assert!(
            got.iter().zip(expect).all(|(g, e)| (g - e).abs() < 1.5),
            "settled {settled}, fw_adr_law {fw_adr_law}: {got:?}"
        );
    }
}

/// Pitch in semitones of a rendered sine over 0.1 to 0.6 s of a held note (rising zero crossings).
fn rendered_env_pitch_semitones(velocity: u8, env_amount: f32) -> f32 {
    let mut s = SynthLayer::legacy(48_000.0);
    s.waveform = crate::synth_types::VaWaveform::Sine;
    s.filter_on = false;
    s.sustain_level = 1.0;
    s.osc_env_to_pitch = true;
    s.osc_env_velocity = true;
    s.osc_env_amount = env_amount;
    s.osc_env_fw_pitch = true;
    s.osc_env_attack_sec = 0.0005;
    s.osc_env_decay_sec = 60.0;
    s.note_on(60, velocity);
    let x: Vec<f32> = (0..28_800).map(|_| s.render_frame()[0]).collect();
    let cross: Vec<f32> = (4_801..x.len())
        .filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0)
        .map(|i| i as f32 - x[i] / (x[i] - x[i - 1]))
        .collect();
    let period = (cross[cross.len() - 1] - cross[0]) / (cross.len() - 1) as f32;
    12.0 * (48_000.0 / period / 261.625_56).log2()
}

/// The rendered pitch against the oracle series of `python tools/synth_osc_env_pitch.py velocity`
/// (capture of Wooden Queen with `kOscEnvVel` patched on, re-run 2026-12-26).
#[test]
fn rendered_pitch_velocity_follows_the_oracle_series() {
    let full = rendered_env_pitch_semitones(127, 0.5);
    assert!(full > 5.0, "{full}");
    for (g, oracle_st) in [(16u8, 2.76f32), (32, 5.517), (98, 16.896)] {
        let velocity = (1..=127u8)
            .find(|&v| crate::synth::key_velocity::key_velocity_g(v) == g)
            .unwrap();
        let got = rendered_env_pitch_semitones(velocity, 0.5) / full;
        let want = oracle_st / 22.067;
        assert!((got - want).abs() < 0.01, "g {g}: {got} vs {want}");
    }
}

/// Per pass `a` of the osc envelope decay on the full machine (`lle_engine_run --probe
/// pno2:0xC0DEC:4`, words `0x3F7FF2D0` and `0x3F7FCFC6`, threshold `0x36B70000`): the engine
/// level after half a second is `a^passes`, with no stop at 0.5.
#[test]
fn osc_envelope_decay_matches_the_full_machine_words() {
    for (decay_sec, a) in [(1.05f32, 0x3F7F_F2D0u32), (0.288, 0x3F7F_CFC6)] {
        let mut s = SynthLayer::new(48_000.0);
        s.osc_env_to_pitch = true;
        s.osc_env_fw_pitch = true;
        s.settled_rates = true;
        s.osc_env_amount = 0.5;
        s.osc_env_attack_sec = 0.0005;
        s.osc_env_decay_sec = decay_sec;
        s.note_on(36, 100);
        let level = |s: &mut SynthLayer, n: u32| {
            for _ in 0..n {
                s.render_frame();
            }
            s.voices.iter().find(|v| v.active).unwrap().oenv
        };
        let early = level(&mut s, 2_400);
        let late = level(&mut s, 12_000);
        let passes = 12_000.0 / 48_000.0 * f64::from(crate::synth::SY_FRAME_RATE_HZ) / 2.0;
        let want = f64::from(f32::from_bits(a)).powf(passes);
        let got = f64::from(late / early);
        assert!(
            (got / want - 1.0).abs() < 0.02,
            "{decay_sec}: {got} vs {want}"
        );
    }
}
