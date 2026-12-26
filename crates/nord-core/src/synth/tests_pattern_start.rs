//! The first point of the arpeggio / gate grid: a Pattern takes position 0 at time 0.

use super::*;

const FS: f32 = 48_000.0;

/// A layer with a custom pattern whose step 0 is a full step and whose step 1 is silent.
fn patterned(mode: ArpMode) -> SynthLayer {
    let mut s = SynthLayer::new(FS);
    s.set_arp_step_law(false); // the walk without the step law
    s.arp_mode = mode;
    s.perf.pattern_on = true;
    s.perf.pattern_custom = true;
    s.perf.custom.len = 2;
    s.perf.custom.gate[0] = 8;
    s.perf.custom.gate[1] = 0;
    s
}

#[test]
fn a_gate_pattern_takes_position_0_at_time_0() {
    let mut s = patterned(ArpMode::Gate);
    s.tick_gate(1.0 / FS);
    assert_eq!(s.perf.cur_len, 8);
    assert_eq!(s.perf.gate_step, 1);
}

#[test]
fn the_legacy_gate_waits_for_the_first_boundary() {
    let mut s = patterned(ArpMode::Gate);
    s.gate_pattern_start = false;
    s.tick_gate(1.0 / FS);
    assert_eq!(s.perf.gate_step, 0);
}

#[test]
fn a_kb_sync_reset_does_not_take_position_0_twice() {
    let mut s = patterned(ArpMode::Gate);
    s.perf.kb_sync = true;
    s.note_on(60, 100);
    s.tick_gate(1.0 / FS);
    assert_eq!(s.perf.cur_len, 8);
    assert_eq!(s.perf.gate_step, 1);
}

#[test]
fn under_the_step_law_the_first_boundary_plays_position_1() {
    let mut s = patterned(ArpMode::Up);
    s.set_arp_step_law(true);
    s.tick_arpeggiator(1.0 / FS);
    assert_eq!(s.perf.gate_step, 1);
    assert_eq!(s.arp_step, 1, "position 0 is a note position and counts");
}

#[test]
fn under_the_step_law_a_held_key_sounds_at_time_0() {
    let mut s = patterned(ArpMode::Up);
    s.set_arp_step_law(true);
    s.note_on(60, 100);
    s.tick_arpeggiator(1.0 / FS);
    assert_eq!(s.arp_active_notes[0], Some(60));
}

#[test]
fn without_the_step_law_or_a_pattern_nothing_is_taken() {
    let mut s = patterned(ArpMode::Up);
    s.tick_arpeggiator(1.0 / FS);
    assert_eq!((s.perf.gate_step, s.arp_step), (0, 0));
    let mut s = patterned(ArpMode::Up);
    s.set_arp_step_law(true);
    s.perf.pattern_on = false;
    s.tick_arpeggiator(1.0 / FS);
    assert_eq!((s.perf.gate_step, s.arp_step), (0, 0));
}
