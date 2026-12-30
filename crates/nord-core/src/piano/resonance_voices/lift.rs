//! Strikes made under the damper pedal. The firmware queues the resonance job while the pedal is
//! down and runs it at the lift, once per struck key, in the order of the latest strikes: only
//! the struck key's voices are built, for the keys that were held at the strike, with the second
//! rise time of the partial table and the stroke level decayed by the time the strike waited, at
//! half the decay word the stroke record holds before its table (`npno_level/rate_table.rs`).
//! Releases made under the pedal are replayed too: a key let go after a strike moves that strike's
//! voices (`release.rs`) even if it is down again at the lift.
//! `docs/research/piano-resonance-voices.md` s9.
//!
//! VERIFIED (ARM runs, `tools/arm_piano_resonance_voices.py`): which voices are built, their
//! gains, rise times and decay.
//! EMPIRICAL: CC64 = 64 does not hold the job back (one uncommitted run).
//! ASSUMED: a sound or program change under the pedal keeps the queued strikes, which build from
//! the sound loaded at the lift.

use super::super::PianoLayer;

/// VERIFIED: the decay steps of a waiting strike per millisecond (`44100 / 24` per second).
/// Checked by `tools/arm_piano_resonance_voices.py`.
const STEPS_PER_MS: f64 = 1.8375;
/// VERIFIED: what the ARM divides the Q23 rate word by, `2^23 + 256`.
/// Checked by `tools/arm_piano_resonance_voices.py`.
const RATE_UNITY: f64 = 8_388_864.0;

/// One queued strike; `order` 0 is an empty slot.
#[derive(Debug, Clone, Copy, Default)]
struct Waiting {
    order: u32,
    velocity: u8,
    /// Keys held at the strike, as played notes.
    held: u128,
    /// Keys let go since the strike.
    let_go: u128,
    frame: u64,
}

/// The strikes waiting for the lift, one per played note. Fixed size; the layer boxes it once.
#[derive(Debug, Clone)]
pub(crate) struct LiftQueue {
    waiting: [Waiting; 128],
    order: u32,
    /// Every key let go under the pedal: what the voices already sounding lose.
    let_go: u128,
}

impl Default for LiftQueue {
    fn default() -> Self {
        Self {
            waiting: [Waiting::default(); 128],
            order: 0,
            let_go: 0,
        }
    }
}

impl LiftQueue {
    /// Queues the strike of `note`, replacing an earlier one of the same note.
    pub(super) fn push(&mut self, note: u8, velocity: u8, held: u128, frame: u64) {
        self.order = self.order.wrapping_add(1).max(1);
        self.waiting[usize::from(note.min(127))] = Waiting {
            order: self.order,
            velocity,
            held,
            let_go: 0,
            frame,
        };
    }

    /// Records a key let go while the damper pedal is down.
    pub(in crate::piano) fn release(&mut self, note: u8) {
        let bit = 1u128 << note.min(127);
        self.let_go |= bit;
        for w in &mut self.waiting {
            w.let_go |= bit;
        }
    }

    pub(in crate::piano) fn clear(&mut self) {
        self.waiting.fill(Waiting::default());
        self.order = 0;
        self.let_go = 0;
    }

    /// The next queued note after strike number `after`, in strike order.
    fn next(&self, after: u32) -> Option<(u8, Waiting)> {
        self.waiting
            .iter()
            .enumerate()
            .filter(|(_, w)| w.order > after)
            .min_by_key(|(_, w)| w.order)
            .map(|(note, &w)| (note as u8, w))
    }
}

/// The stroke level `q23` after `ms` of waiting: `q23 (rate_word / (2^23 + 256))^(1.8375 ms)`.
pub(super) fn decayed(q23: u32, rate_word: u32, ms: f32) -> u32 {
    if rate_word == 0 {
        return q23;
    }
    let factor = (f64::from(rate_word) / RATE_UNITY).powf(f64::from(ms) * STEPS_PER_MS);
    (f64::from(q23) * factor) as u32
}

impl PianoLayer {
    /// Runs the queued jobs at a damper lift.
    pub(in crate::piano) fn build_lifted_resonance(&mut self) {
        self.retarget_struck_resonance_without(self.lift_queue.let_go, 0);
        let mut after = 0;
        let build = self.resonance_voices_active() && self.effective_string_res();
        while let Some((note, w)) = self.lift_queue.next(after).filter(|_| build) {
            after = w.order;
            let ms = (self.frames.saturating_sub(w.frame)) as f32 * 1000.0 / self.sample_rate;
            let since = self.voice_serial;
            self.build_resonance_voices(note, w.velocity, Some((w.held, ms)));
            self.retarget_struck_resonance_without(w.let_go, since);
        }
        self.lift_queue.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{layer, tables, voices};
    use super::*;
    use std::sync::Arc;

    fn run(p: &mut PianoLayer, samples: usize) {
        for _ in 0..samples {
            p.render_frame();
        }
    }

    /// `(amp, gain)` of the live struck key voice.
    fn struck(p: &PianoLayer) -> Option<(f32, f32)> {
        p.voices
            .iter()
            .find(|v| v.active && v.resonance.is_some_and(|r| r.is_struck()))
            .map(|v| (v.amp, v.gain))
    }

    #[test]
    fn a_strike_under_the_pedal_builds_the_struck_voices_at_the_lift() {
        let mut p = layer(0);
        p.note_on(48, 90);
        p.set_damper_pedal(true, 127);
        p.note_on(60, 100);
        // The struck key is released before the lift; its voices are built all the same.
        p.note_off(60);
        assert_eq!(voices(&p), vec![]);
        p.set_damper_pedal(false, 0);
        // No voice of a held key, only the partial of the struck key.
        assert_eq!(voices(&p), vec![(60, Some(0))]);
        p.note_off(48);
        assert_eq!(voices(&p), vec![]);
    }

    #[test]
    fn a_lifted_job_sees_the_keys_held_at_its_strike() {
        // 48 is struck first: its job sees no other key. 60's job sees 48.
        let mut p = layer(0);
        p.set_damper_pedal(true, 127);
        p.note_on(48, 90);
        p.note_on(60, 100);
        p.set_damper_pedal(false, 0);
        assert_eq!(voices(&p), vec![(60, Some(0))]);
        // A key let go before the lift still counts for the build, then ramps down from its
        // built gain over 100 ms (`docs/research/piano-resonance-voices.md` s12).
        let mut p = layer(0);
        p.note_on(48, 90);
        p.set_damper_pedal(true, 127);
        p.note_on(60, 100);
        p.note_off(48);
        p.set_damper_pedal(false, 0);
        assert_eq!(voices(&p), vec![]);
        run(&mut p, 2);
        assert!(struck(&p).is_some_and(|(_, g)| g > 0.0));
        run(&mut p, 4802);
        assert_eq!(struck(&p), None);
        // Pressed again, the key is still lost to the earlier strike; its own job counts 60.
        let mut t = Arc::try_unwrap(tables()).unwrap();
        t.intervals[1] = (12, 0, 4 << 21);
        let mut p = layer(0);
        p.resonance_tables = Some(Arc::new(t));
        p.note_on(48, 90);
        p.set_damper_pedal(true, 127);
        p.note_on(60, 100);
        p.note_off(48);
        p.note_on(48, 90);
        p.set_damper_pedal(false, 0);
        run(&mut p, 2);
        // 60's voice is gone; 48's partial (key 48, 60 held an octave up) is left.
        assert_eq!(voices(&p), vec![(48, Some(0))]);
        // A key let go before the strike does not count.
        let mut p = layer(0);
        p.note_on(48, 90);
        p.set_damper_pedal(true, 127);
        p.note_off(48);
        p.note_on(60, 100);
        p.set_damper_pedal(false, 0);
        assert_eq!(voices(&p), vec![]);
    }

    #[test]
    fn all_sound_off_drops_the_waiting_strikes() {
        let mut p = layer(0);
        p.note_on(48, 90);
        p.set_damper_pedal(true, 127);
        p.note_on(60, 100);
        p.cut_voices();
        p.note_on(48, 90);
        p.set_damper_pedal(false, 0);
        assert_eq!(voices(&p), vec![]);
    }

    #[test]
    fn the_lifted_voice_rises_over_the_second_time_of_the_table() {
        let mut t = Arc::try_unwrap(tables()).unwrap();
        t.partials[0].held_ms = 100;
        let mut p = layer(0);
        p.resonance_tables = Some(Arc::new(t));
        p.note_on(48, 90);
        p.set_damper_pedal(true, 127);
        p.note_on(60, 100);
        p.set_damper_pedal(false, 0);
        let target = 3.0 / 4.0 * 10.0f32.powf(-3.0 / 20.0);
        run(&mut p, 2400);
        assert!((struck(&p).unwrap().1 - target / 2.0).abs() < 1e-4);
    }

    #[test]
    fn a_waiting_strike_is_decayed_by_its_wait() {
        // The ARM run: stroke level 912838, decay word 0x7FFF8B, 1005 ms and 4005 ms.
        for (ms, want) in [(1005.0, 840_877.0f32), (4005.0, 658_085.0)] {
            let got = decayed(912_838, 0x7F_FF8B, ms) as f32;
            assert!((got - want).abs() < 8.0, "{ms}: {got}");
        }
        assert_eq!(decayed(912_838, 0, 1000.0), 912_838);
    }

    #[test]
    fn the_queue_keeps_the_order_of_the_latest_strikes() {
        let mut q = LiftQueue::default();
        q.push(72, 10, 0, 1);
        q.push(67, 20, 1 << 48, 2);
        q.push(72, 30, 0, 3);
        let (note, first) = q.next(0).unwrap();
        assert_eq!((note, first.velocity, first.held), (67, 20, 1 << 48));
        let (note, second) = q.next(first.order).unwrap();
        assert_eq!((note, second.velocity, second.frame), (72, 30, 3));
        assert!(q.next(second.order).is_none());
        q.clear();
        assert!(q.next(0).is_none());
    }
}
