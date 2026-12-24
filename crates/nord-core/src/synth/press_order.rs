//! Which held key a mono layer returns to with priority Off (default since D1314b,
//! `--synth-mono-return-law`, `docs/research/synth-voice-mode.md`).
//!
//! VERIFIED (run, `tools/arm_voice_mode.py keys`, v1.66, Mono and Legato): when the sounding key is
//! released the firmware returns to the previously pressed key still held, not to the highest one,
//! and the key word keeps the velocity of the last pressed key.

/// Press order of the keys of one layer. Fixed size: no allocation on the note path.
#[derive(Debug, Clone)]
pub(super) struct PressOrder {
    /// `stamp[note]`: press number of the latest press of `note`; 0 = never pressed.
    stamp: [u64; 128],
    presses: u64,
    velocity: u8,
}

impl Default for PressOrder {
    fn default() -> Self {
        Self {
            stamp: [0; 128],
            presses: 0,
            velocity: 0,
        }
    }
}

impl PressOrder {
    pub(super) fn press(&mut self, note_idx: usize, velocity: u8) {
        self.presses += 1;
        self.stamp[note_idx] = self.presses;
        self.velocity = velocity;
    }

    /// The most recently pressed note among `held`.
    pub(super) fn latest_held(&self, held: &[bool; 128]) -> Option<usize> {
        (0..128).filter(|&n| held[n]).max_by_key(|&n| self.stamp[n])
    }

    /// Velocity of the last pressed key, held or not.
    pub(super) fn last_velocity(&self) -> u8 {
        self.velocity
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SynthLayer;
    use crate::synth_types::NotePriority;

    fn mono(law: bool, legato: bool) -> SynthLayer {
        let mut s = SynthLayer::new(48_000.0);
        s.mono = true;
        s.legato = legato;
        s.mono_return_law = law;
        s
    }

    fn sounding(s: &SynthLayer) -> (u8, f32) {
        let v = s.voices.iter().find(|v| v.active && v.gate).unwrap();
        (v.note, v.velocity * 127.0)
    }

    #[test]
    fn latest_held_follows_press_order_not_pitch() {
        let mut order = PressOrder::default();
        let mut held = [false; 128];
        assert_eq!(order.latest_held(&held), None);
        for n in [67, 60, 64] {
            order.press(n, 90);
            held[n] = true;
        }
        assert_eq!(order.latest_held(&held), Some(64));
        held[64] = false;
        assert_eq!(order.latest_held(&held), Some(60));
        order.press(67, 40);
        assert_eq!(order.latest_held(&held), Some(67));
        assert_eq!(order.last_velocity(), 40);
    }

    /// The firmware capture of the doc: 67, 60, 64 pressed, then released 64, 60.
    #[test]
    fn the_law_returns_to_the_previous_key_with_the_last_velocity() {
        let mut s = mono(true, false);
        s.note_on(67, 100);
        s.note_on(60, 80);
        s.note_on(64, 60);
        s.note_off(64);
        let (note, velocity) = sounding(&s);
        assert_eq!(note, 60);
        assert!((velocity - 60.0).abs() < 0.5, "{velocity}");
        s.note_off(60);
        assert_eq!(sounding(&s).0, 67);
        assert!((sounding(&s).1 - 60.0).abs() < 0.5);
    }

    #[test]
    fn releasing_a_silent_held_key_changes_nothing() {
        let mut s = mono(true, true);
        s.note_on(67, 100);
        s.note_on(60, 80);
        s.note_on(64, 60);
        s.note_off(60);
        assert_eq!(sounding(&s).0, 64);
        s.note_off(64);
        assert_eq!(sounding(&s).0, 67);
        s.note_off(67);
        assert!(!s.voices.iter().any(|v| v.gate));
    }

    #[test]
    fn without_the_law_the_highest_held_key_comes_back() {
        let mut s = mono(false, false);
        s.mono_return_law = false;
        s.note_on(67, 100);
        s.note_on(60, 80);
        s.note_on(64, 60);
        s.note_off(64);
        assert_eq!(sounding(&s).0, 67);
        assert!(SynthLayer::new(48_000.0).mono_return_law);
    }

    #[test]
    fn low_and_high_priority_keep_their_own_order_and_velocity() {
        // Lo sounds 60 (67 is ignored), Hi sounds 67 (60 is ignored); both fall back to 64.
        for (priority, first) in [(NotePriority::Lo, 60), (NotePriority::Hi, 67)] {
            let mut s = mono(true, false);
            s.note_priority = priority;
            s.note_on(64, 100);
            s.note_on(60, 80);
            s.note_on(67, 60);
            assert_eq!(sounding(&s).0, first);
            s.note_off(first);
            let (note, velocity) = sounding(&s);
            assert_eq!(note, 64);
            // The key it falls back to keeps its own velocity, unlike priority Off.
            assert!((velocity - 100.0).abs() < 0.5, "{velocity}");
        }
    }
}
