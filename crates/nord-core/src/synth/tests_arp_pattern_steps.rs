//! Step numbering with a Pattern on, as the booted firmware numbers it: the step counter advances
//! once per pattern position that triggers a note, whether or not a key is held, and KB Sync
//! restarts the pattern at its first step (`docs/research/arp-step-law.md` section 6).

use super::*;

/// 480 BPM: one step is 3,000 frames at 48 kHz.
const STEP: usize = 3_000;
const CHORD: [u8; 3] = [60, 64, 67];
/// `E . E E . . E E` in eighths of a step.
const RESTS: [u8; 8] = [4, 0, 4, 4, 0, 0, 4, 4];

/// An Up arpeggio under the step law playing the 8-step custom pattern `gate` / `tie`.
fn layer(gate: [u8; 8], tie: [bool; 8], kb_sync: bool) -> SynthLayer {
    let mut s = SynthLayer::new(48_000.0);
    s.arp_mode = ArpMode::Up;
    s.arp_rate_bpm = 480.0;
    s.set_arp_step_law(true);
    s.perf.kb_sync = kb_sync;
    s.perf.pattern_on = true;
    s.perf.pattern_custom = true;
    s.perf.custom.len = 8;
    s.perf.custom.gate[..8].copy_from_slice(&gate);
    s.perf.custom.tie[..8].copy_from_slice(&tie);
    s
}

fn press(s: &mut SynthLayer) {
    CHORD.iter().for_each(|&n| s.note_on(n, 100));
}

fn release(s: &mut SynthLayer) {
    CHORD.iter().for_each(|&n| s.note_off(n));
}

/// Renders `frames` and returns the frames, counted from `from`, at which the step counter moved.
fn advances(s: &mut SynthLayer, from: usize, frames: usize) -> Vec<usize> {
    let mut last = s.arp_step;
    let mut out = Vec::new();
    for i in from..from + frames {
        s.render_frame();
        if s.arp_step != last {
            last = s.arp_step;
            out.push(i);
        }
    }
    out
}

/// Grid points (in steps) nearest to each frame of `at`.
fn grid(at: &[usize]) -> Vec<usize> {
    at.iter().map(|&f| (f + STEP / 2) / STEP).collect()
}

#[test]
fn kb_sync_restarts_the_pattern_at_its_first_step() {
    let mut s = layer(RESTS, [false; 8], true);
    press(&mut s);
    // ARM harness: notes at pattern positions 0, 2, 3, 6, 7 counted from the key press.
    assert_eq!(grid(&advances(&mut s, 0, 8 * STEP)), [0, 2, 3, 6, 7]);
}

/// Gates, ties, the first five triggering positions and the triggers per 8-step cycle.
type Case = ([u8; 8], [bool; 8], [usize; 5], usize);

#[test]
fn rests_and_ties_are_not_counted_with_or_without_keys() {
    // `Q` on steps 1 and 4 holds into the next step, which triggers nothing.
    let ties = [false, true, false, false, true, false, false, false];
    let cases: [Case; 2] = [
        (RESTS, [false; 8], [0, 2, 3, 6, 7], 5),
        ([4, 8, 4, 4, 8, 8, 4, 4], ties, [0, 1, 3, 4, 6], 6),
    ];
    for (gate, tie, first_positions, per_cycle) in cases {
        let mut s = layer(gate, tie, false);
        press(&mut s);
        // KB Sync off: time 0 is the first grid point, so position p plays at grid point p.
        // Windows run from half a step before a cycle, so each holds its 8 grid points.
        let mut at = advances(&mut s, 0, 8 * STEP - STEP / 2);
        assert_eq!(grid(&at)[..5], first_positions);
        release(&mut s);
        let released = advances(&mut s, 8 * STEP - STEP / 2, 8 * STEP);
        assert_eq!(released.len(), per_cycle, "one pattern cycle without keys");
        assert!(s.arp_active_notes.iter().all(Option::is_none));
        press(&mut s);
        let again = advances(&mut s, 16 * STEP - STEP / 2, 8 * STEP);
        at.truncate(per_cycle);
        let shifted: Vec<usize> = grid(&at).iter().map(|g| g + 16).collect();
        assert_eq!(grid(&again), shifted, "the pattern kept running");
    }
}

#[test]
fn without_the_step_law_nothing_counts_while_released() {
    let mut s = layer(RESTS, [false; 8], false);
    s.set_arp_step_law(false);
    press(&mut s);
    advances(&mut s, 0, 4 * STEP);
    release(&mut s);
    advances(&mut s, 0, 8 * STEP);
    assert_eq!(s.arp_step, 0);
}

#[test]
fn without_the_step_law_kb_sync_still_starts_at_the_second_step() {
    // Unchanged default behaviour, recorded in `arp-step-law.md` section 6.
    let mut s = layer(RESTS, [false; 8], true);
    s.set_arp_step_law(false);
    press(&mut s);
    assert_eq!(grid(&advances(&mut s, 0, 8 * STEP)), [1, 2, 5, 6, 7]);
}

#[test]
fn a_gate_turned_on_after_the_key_press_starts_at_the_first_step() {
    let mut s = layer(RESTS, [false; 8], true);
    s.arp_mode = ArpMode::Off;
    press(&mut s);
    s.arp_mode = ArpMode::Gate;
    // Gate length in the middle of each step of one cycle.
    let mut lengths = [0; 8];
    for length in &mut lengths {
        for frame in 0..STEP {
            s.render_frame();
            if frame == STEP / 2 {
                *length = s.perf.cur_len;
            }
        }
    }
    assert_eq!(lengths, RESTS);
}
