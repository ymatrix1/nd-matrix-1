//! `SynthLayer::osc_env_linear_attack`: the firmware's linear osc envelope attack.

use super::*;

fn layer(on: bool) -> SynthLayer {
    let mut s = SynthLayer::new(48_000.0);
    s.osc_env_linear_attack = on;
    s.osc_env_attack_sec = 0.1;
    s.osc_env_decay_sec = 45.0; // Hold
    s.osc_env_amount = 1.0;
    s
}

/// The osc envelope level after `seconds` of a held key.
fn level_after(on: bool, seconds: f32) -> f32 {
    let mut s = layer(on);
    s.note_on(48, 100);
    for _ in 0..(seconds * 48_000.0) as usize {
        s.render_frame();
    }
    s.voices.iter().find(|v| v.active).expect("a voice").oenv
}

#[test]
fn a_new_layer_has_the_switch_off() {
    assert!(!SynthLayer::new(48_000.0).osc_env_linear_attack);
}

/// Full machine, `Leaky Stabs II` (attack 31 ms): the level `DM(0xC118E)` rises by the same step
/// every tick and reaches 1.0 after the displayed time (`docs/research/synth-osc-env-attack.md`).
#[test]
fn the_attack_is_a_straight_line_to_full_at_the_displayed_time() {
    for (seconds, want) in [(0.025, 0.25), (0.05, 0.5), (0.075, 0.75)] {
        let got = level_after(true, seconds);
        assert!((got - want).abs() < 2e-3, "{seconds} s: {got}");
    }
    assert_eq!(level_after(true, 0.101), 1.0);
}

#[test]
fn the_default_attack_is_the_old_exponential_approach() {
    let got = level_after(false, 0.1);
    assert!((got - (1.0 - (-1.0f32).exp())).abs() < 2e-3, "{got}");
}

#[test]
fn a_replacement_layer_keeps_the_switch() {
    let mut fresh = SynthLayer::new(48_000.0);
    fresh.keep_run_switches(&layer(true));
    assert!(fresh.osc_env_linear_attack);
}
