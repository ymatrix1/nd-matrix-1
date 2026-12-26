//! The ARM's arpeggiator step selector (`SynthLayer::arp_step_law`, opt-in
//! `--synth-arp-step-law`).
//!
//! VERIFIED: the selector `0xC01DC280` (v1.66). `tools/arm_arp_select.py check` runs the ARM
//! routine against the same rules on 50,720 field combinations with 0 mismatches
//! (`docs/research/arp-step-law.md`). It picks pool *positions*; position `i` is the chord key
//! `i % n` (ascending) raised `i / n` octaves, so a chord wider than an octave is not walked in
//! pitch order. Arp plays one position; Poly plays a window of `n` consecutive positions, which the
//! direction moves.

use super::arp_pool::range_steps;
use super::*;

/// VERIFIED (listing of `0xC01E81DC`): a note above 120 is folded to `108 + (note - 120) % 12`.
const TOP_NOTE: u16 = 120;

/// VERIFIED (listing, `check`): multiplier, increment and second-word feedback of the Random
/// generator.
const RNG_MULTIPLIER: u32 = 0x0BB3_8435;
const RNG_INCREMENT: u32 = 0x3619_636B;
const RNG_FEEDBACK: u32 = 0x1D87_2B41;
const RNG_RESEED: u32 = 0x24CE;

/// Program direction field: Up, Down, Up/Down, Random.
const DOWN: u8 = 1;
const UPDOWN: u8 = 2;
const RANDOM: u8 = 3;

/// The two words of the generator. ASSUMED: they start at zero; on the hardware they depend on
/// everything that drew from them before, so no sequence is reproducible.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ArpRng {
    a: u32,
    b: u32,
}

impl ArpRng {
    /// One draw, `0..=255`.
    fn byte(&mut self) -> u32 {
        self.a = self
            .a
            .wrapping_mul(RNG_MULTIPLIER)
            .wrapping_add(RNG_INCREMENT);
        if self.a == 0 {
            self.a = RNG_INCREMENT;
        }
        self.b = match self.b {
            0 => RNG_RESEED,
            b => (b << 1) ^ if b >> 31 == 1 { RNG_FEEDBACK } else { 0 },
        };
        self.a.wrapping_add(self.b) & 0xFF
    }
}

/// ZIG ZAG walk `0, 2, 1, 3, 2, 4, ...` of the unbounded step counter.
fn zigzag(k: usize) -> usize {
    (k >> 1) + 2 * (k & 1)
}

/// Position of an Up/Down walk over `size` choices. With ZIG ZAG the walk is not the mirrored Up
/// zig zag: it runs a half period of `2 (size - 3)` steps up and the reflection of it down.
fn updown(step: usize, size: usize, zig: bool) -> usize {
    if size <= 1 {
        return 0;
    }
    if !zig {
        let cycle = 2 * size - 2;
        let pos = step % cycle;
        return if pos >= size { cycle - pos } else { pos };
    }
    match size {
        2 => step & 1,
        3 => 2 * (step & 1),
        _ => {
            let cycle = 4 * (size - 3);
            let (half, pos) = (cycle / 2, step % cycle);
            if pos < half {
                zigzag(pos) % size
            } else {
                size - 1 - zigzag(pos - half) % size
            }
        }
    }
}

/// Position among `size` choices of step `step` in program direction `direction`.
fn position(direction: u8, zig: bool, step: usize, size: usize, rng: &mut ArpRng) -> usize {
    let size = size.max(1);
    let walked = if zig { zigzag(step) } else { step };
    match direction {
        DOWN => size - 1 - walked % size,
        UPDOWN => updown(step, size, zig),
        RANDOM => (rng.byte() as usize * size) >> 8,
        _ => walked % size,
    }
}

/// Pool position of Poly voice `slot` when the window of `keys` positions starts at `offset`.
fn window_position(slot: usize, offset: usize, keys: usize) -> usize {
    slot + keys * ((offset + keys - 1 - slot) / keys)
}

/// Sounding note of pool position `index` over the ascending chord.
fn pool_note(index: usize, chord: &[u8]) -> u8 {
    let note = u16::from(chord[index % chord.len()]) + 12 * (index / chord.len()) as u16;
    if note > TOP_NOTE {
        (108 + (note - TOP_NOTE) % 12) as u8
    } else {
        note as u8
    }
}

/// How long after a grid step a first key still plays it.
///
/// EMPIRICAL (LLE, v1.66, steps of 62.5 and 125 ms, Master Clock on and off): a key 10 ms after
/// the step sounds at once, one 11 ms after it waits for the next step
/// (`docs/research/arp-start-phase.md`).
const LATE_KEY_SEC: f32 = 0.0105;

impl SynthLayer {
    /// Plays one step of the selector over the ascending held keys `chord` (not empty).
    pub(super) fn trigger_step_law(&mut self, chord: &[u8]) {
        let keys = chord.len();
        let (octaves, extra) = range_steps(self.firmware_range_raw());
        let pool = keys * usize::from(octaves) + extra.min(keys);
        let zig = self.perf.zigzag;
        let step = self.arp_step;
        self.arp_step = step.wrapping_add(1);

        if self.arp_mode == ArpMode::Poly {
            // The offset walks the windows that fit the pool.
            let windows = pool - keys + 1;
            let offset = if windows > 1 {
                position(
                    self.arp_direction,
                    zig,
                    step,
                    windows,
                    &mut self.arp_law_rng,
                )
            } else {
                0
            };
            // VERIFIED (ARM capture, a Mono program): one voice takes the first slot's note.
            let slots = if self.mono { 1 } else { keys };
            for slot in 0..slots.min(MAX_SYNTH_VOICES) {
                self.trigger_pool_note(slot, window_position(slot, offset, keys), chord);
            }
            return;
        }

        // Arp: remember the direction, which Poly keeps using when the mode changes.
        self.arp_direction = match self.arp_mode {
            ArpMode::Down => DOWN,
            ArpMode::UpDown => UPDOWN,
            ArpMode::Random => RANDOM,
            _ => 0,
        };
        let index = position(self.arp_direction, zig, step, pool, &mut self.arp_law_rng);
        self.trigger_pool_note(0, index, chord);
    }

    fn trigger_pool_note(&mut self, slot: usize, index: usize, chord: &[u8]) {
        let note = pool_note(index, chord);
        let source = usize::from(chord[index % chord.len()]);
        self.arp_active_notes[slot] = Some(note);
        let velocity = self.accent_velocity(self.held_velocities[source]);
        self.perf.voice_pan = self.step_pan();
        self.trigger_voice(note, velocity, self.held_gains[source]);
        self.perf.voice_pan = 0.0;
    }

    /// With no key held and KB Sync off the ARM's step counter keeps counting, so the next chord
    /// joins the running grid. Returns `false` when the counter should restart instead.
    ///
    /// VERIFIED: ARM harness, Master Clock off (`arm_arp_select.py fields --again`): KB Sync on
    /// restarts at step 0, off continues the count over the released time.
    /// VERIFIED: with a Pattern on, the pattern keeps running and only its note positions count,
    /// not rests or tied-into steps (`fields --again` with `A.gate=0xF0C` and `0x608`,
    /// `docs/research/arp-step-law.md` section 6).
    pub(super) fn step_law_free_runs(&mut self, inv_fs: f32) -> bool {
        if !self.arp_step_law || self.perf.kb_sync {
            return false;
        }
        let step_sec = self.step_seconds();
        self.arp_sample_counter += inv_fs;
        if self.arp_sample_counter >= step_sec {
            self.arp_sample_counter -= step_sec;
            if !self.pattern_rest() {
                self.arp_step = self.arp_step.wrapping_add(1);
                self.perf.step_missed = true;
            }
        }
        true
    }

    /// The first key after a pause, at most [`LATE_KEY_SEC`] after a step of the running grid,
    /// still plays that step. Clears the marker, so it holds for the first key only.
    ///
    /// Arp mode without a Pattern only: Poly and Patterns were not measured.
    pub(super) fn late_key_plays_missed_step(&mut self) -> bool {
        let missed = std::mem::take(&mut self.perf.step_missed);
        missed
            && self.arp_step_law
            && !self.perf.kb_sync
            && !self.perf.pattern_on
            && self.arp_mode != ArpMode::Poly
            && self.arp_sample_counter <= LATE_KEY_SEC
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_match_the_selector() {
        let mut rng = ArpRng::default();
        let mut run = |direction, zig, size: usize, steps: usize| -> Vec<usize> {
            (0..steps)
                .map(|s| position(direction, zig, s, size, &mut rng))
                .collect()
        };
        assert_eq!(run(0, false, 3, 5), [0, 1, 2, 0, 1]);
        assert_eq!(run(DOWN, false, 3, 4), [2, 1, 0, 2]);
        assert_eq!(run(UPDOWN, false, 4, 7), [0, 1, 2, 3, 2, 1, 0]);
        assert_eq!(run(0, true, 5, 8), [0, 2, 1, 3, 2, 4, 3, 0]);
        assert_eq!(run(DOWN, true, 5, 4), [4, 2, 3, 1]);
        assert_eq!(run(UPDOWN, true, 2, 4), [0, 1, 0, 1]);
        assert_eq!(run(UPDOWN, true, 3, 4), [0, 2, 0, 2]);
        assert_eq!(run(UPDOWN, true, 5, 9), [0, 2, 1, 3, 4, 2, 3, 1, 0]);
    }

    #[test]
    fn random_covers_the_pool_with_the_arm_generator() {
        let mut rng = ArpRng::default();
        assert_eq!(rng.byte(), (RNG_INCREMENT + RNG_RESEED) & 0xFF);
        let mut seen = [false; 7];
        for s in 0..200 {
            seen[position(RANDOM, false, s, 7, &mut rng)] = true;
        }
        assert!(seen.iter().all(|&x| x));
    }

    #[test]
    fn window_positions_keep_each_slot_on_its_key() {
        let at = |offset| [0, 1, 2].map(|slot| window_position(slot, offset, 3));
        assert_eq!(at(0), [0, 1, 2]);
        assert_eq!(at(1), [3, 1, 2]);
        assert_eq!(at(4), [6, 4, 5]);
    }

    #[test]
    fn high_notes_fold_back() {
        assert_eq!(pool_note(1, &[108, 120]), 120);
        assert_eq!(pool_note(2, &[108, 120]), 120);
        assert_eq!(pool_note(1, &[115, 121]), 109);
        assert_eq!(pool_note(0, &[127]), 115);
    }

    /// A layer under the law holding 79, 48 and 64 with the stored RANGE 47.
    fn wide_chord(mode: ArpMode) -> SynthLayer {
        let mut synth = SynthLayer::new(48_000.0);
        synth.arp_mode = mode;
        synth.arp_rate_bpm = 480.0;
        synth.set_arp_step_law(true);
        synth.arp_range_raw = 47;
        // Two octaves and one note, as a program load shows raw 47.
        synth.arp_octave_range = 2;
        synth.perf.range_extra_thirds = 1;
        for key in [79, 48, 64] {
            synth.note_on(key, 100);
        }
        synth
    }

    /// Sorted sounding arp notes at each of `steps` steps.
    fn steps_of(synth: &mut SynthLayer, steps: usize) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let mut last = synth.arp_step;
        while out.len() < steps {
            synth.render_frame();
            if synth.arp_step != last {
                last = synth.arp_step;
                let mut notes: Vec<u8> = synth.arp_active_notes.iter().flatten().copied().collect();
                notes.sort_unstable();
                out.push(notes);
            }
        }
        out
    }

    #[test]
    fn arp_up_walks_positions_as_the_arm_capture_does() {
        // ARM harness, range raw 47 over 48 64 79: 64 79 60 76 91 from step 1.
        let got = steps_of(&mut wide_chord(ArpMode::Up), 8);
        assert_eq!(got.concat(), [48, 64, 79, 60, 76, 91, 72, 48]);
    }

    #[test]
    fn poly_moves_a_window_as_the_arm_capture_does() {
        let want = [
            [48, 64, 79],
            [60, 64, 79],
            [60, 76, 79],
            [60, 76, 91],
            [72, 76, 91],
            [48, 64, 79],
        ];
        assert_eq!(steps_of(&mut wide_chord(ArpMode::Poly), 6), want);
    }

    #[test]
    fn a_mono_poly_arp_plays_the_first_slot() {
        let mut synth = wide_chord(ArpMode::Poly);
        synth.mono = true;
        let got = steps_of(&mut synth, 6).concat();
        assert_eq!(got, [48, 60, 60, 60, 72, 48]);
    }

    #[test]
    fn kb_sync_off_keeps_the_step_count_over_a_release() {
        let step_after_gap = |law: bool| {
            let mut synth = wide_chord(ArpMode::Up);
            synth.arp_step_law = law;
            synth.perf.kb_sync = false;
            steps_of(&mut synth, 2);
            for key in [79, 48, 64] {
                synth.note_off(key);
            }
            // Three steps of 62.5 ms.
            for _ in 0..9_100 {
                synth.render_frame();
            }
            synth.arp_step
        };
        assert_eq!(step_after_gap(true), 5);
        assert_eq!(step_after_gap(false), 0);
    }

    /// Step count and sounding notes right after a key `late` samples after a missed step.
    fn first_key_after_step(late: usize, setup: fn(&mut SynthLayer)) -> (usize, usize) {
        let mut synth = SynthLayer::new(48_000.0);
        synth.arp_step_law = true;
        synth.arp_mode = ArpMode::Up;
        synth.arp_rate_bpm = 240.0; // 125 ms, 6,000 samples
        setup(&mut synth);
        while synth.arp_step == 0 {
            synth.render_frame();
        }
        for _ in 0..late {
            synth.render_frame();
        }
        synth.note_on(60, 100);
        synth.render_frame();
        (
            synth.arp_step,
            synth.arp_active_notes.iter().flatten().count(),
        )
    }

    #[test]
    fn a_late_first_key_plays_the_step_it_missed() {
        assert_eq!(first_key_after_step(480, |_| ()), (1, 1), "10 ms late");
        assert_eq!(first_key_after_step(528, |_| ()), (1, 0), "11 ms late");
    }

    #[test]
    fn the_late_key_rule_is_limited_to_what_was_measured() {
        let poly = |s: &mut SynthLayer| s.arp_mode = ArpMode::Poly;
        assert_eq!(first_key_after_step(240, poly).1, 0);
        let pattern = |s: &mut SynthLayer| {
            s.perf.pattern_on = true;
            s.perf.pattern_preset = 1;
        };
        assert_eq!(first_key_after_step(240, pattern).1, 0);
    }

    #[test]
    fn a_stopped_grid_forgets_the_missed_step() {
        type Edit = fn(&mut SynthLayer);
        // Each change stops the grid just after a missed step; undoing it must not revive the step.
        let changes: [(Edit, Edit); 3] = [
            (|s| s.arp_mode = ArpMode::Off, |s| s.arp_mode = ArpMode::Up),
            (|s| s.arp_mode = ArpMode::Gate, |s| s.arp_mode = ArpMode::Up),
            (|s| s.perf.kb_sync = true, |s| s.perf.kb_sync = false),
        ];
        for (case, (stop, resume)) in changes.into_iter().enumerate() {
            let mut synth = SynthLayer::new(48_000.0);
            synth.arp_step_law = true;
            synth.arp_mode = ArpMode::Up;
            synth.arp_rate_bpm = 240.0;
            while synth.arp_step == 0 {
                synth.render_frame();
            }
            stop(&mut synth);
            synth.render_frame();
            resume(&mut synth);
            synth.note_on(60, 100);
            synth.render_frame();
            assert_eq!(synth.arp_active_notes[0], None, "case {case}");
        }
    }

    #[test]
    fn a_late_second_key_does_not_play_the_step_again() {
        let mut synth = SynthLayer::new(48_000.0);
        synth.arp_step_law = true;
        synth.arp_mode = ArpMode::Up;
        synth.arp_rate_bpm = 240.0;
        while synth.arp_step == 0 {
            synth.render_frame();
        }
        synth.note_on(60, 100);
        synth.render_frame();
        synth.note_on(64, 100);
        synth.render_frame();
        assert_eq!(synth.arp_active_notes[0], Some(60));
        assert_eq!(synth.arp_step, 1);
    }

    #[test]
    fn an_edited_panel_range_uses_the_arm_detents() {
        let mut synth = wide_chord(ArpMode::Up);
        assert_eq!(synth.firmware_range_raw(), 47.0);
        synth.arp_octave_range = 3;
        synth.perf.range_extra_thirds = 0;
        assert_eq!(synth.firmware_range_raw(), 64.0, "two whole octaves up");
        synth.arp_range_morphed = Some(96);
        assert_eq!(synth.firmware_range_raw(), 96.0);
    }

    #[test]
    fn the_law_is_off_by_default() {
        assert!(!SynthLayer::new(48_000.0).arp_step_law);
    }
}
