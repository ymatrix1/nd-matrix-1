//! Note events of an arpeggiator whose layer sends MIDI instead of audio (Extern mode, manual
//! OS v1.6x p.47). The layer records them while it renders; the engine drains them after the
//! generate stage. A fixed buffer: nothing here allocates.

use super::{SynthLayer, MAX_SYNTH_VOICES};

/// ASSUMED: room for four full polyphonic chords of releases and strikes per rendered chunk (a
/// chunk is far shorter than one step). Overflow drops the newest strikes, never a release that
/// still fits.
const CAPACITY: usize = 8 * MAX_SYNTH_VOICES;

/// Velocity `0` is a release.
#[derive(Debug, Clone)]
pub(crate) struct ArpMidi {
    on: bool,
    len: usize,
    events: [(u8, u8); CAPACITY],
}

impl Default for ArpMidi {
    fn default() -> Self {
        Self {
            on: false,
            len: 0,
            events: [(0, 0); CAPACITY],
        }
    }
}

impl ArpMidi {
    fn push(&mut self, note: u8, velocity: u8) {
        if self.len < CAPACITY {
            self.events[self.len] = (note, velocity);
            self.len += 1;
        }
    }
}

impl SynthLayer {
    /// Makes the arpeggiator record note events (`true`) instead of starting voices.
    pub(crate) fn set_arp_midi(&mut self, on: bool) {
        self.arp_midi.on = on;
    }

    /// True while the arpeggiator records events: the caller of a voice start returns early.
    pub(super) fn record_arp_on(&mut self, note: u8, velocity: u8) -> bool {
        if self.arp_midi.on {
            self.arp_midi.push(note, velocity.clamp(1, 127));
        }
        self.arp_midi.on
    }

    pub(super) fn record_arp_off(&mut self, note: u8) {
        if self.arp_midi.on {
            self.arp_midi.push(note, 0);
        }
    }

    /// Ends what an arpeggiator that was switched away still sounds, on the MIDI out and on the
    /// voices no key release can reach
    /// (`switching_the_arpeggiator_away_releases_its_transposed_notes`). A held key keeps its
    /// voice (`switching_the_arpeggiator_away_keeps_the_notes_of_held_keys`).
    pub(super) fn end_switched_off_arp(&mut self) {
        if !self.arp_consumes_notes() {
            self.drop_arp_notes(true);
        }
    }

    /// Takes the recorded events one at a time, in order (`index` counts from 0); clears the
    /// buffer at the end.
    pub(crate) fn take_arp_midi(&mut self, index: usize) -> Option<(u8, u8)> {
        if index < self.arp_midi.len {
            return Some(self.arp_midi.events[index]);
        }
        self.arp_midi.len = 0;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_recorded_only_when_switched_on_and_drain_once() {
        let mut s = SynthLayer::new(48_000.0);
        assert!(!s.record_arp_on(60, 90));
        s.set_arp_midi(true);
        assert!(s.record_arp_on(60, 90));
        s.record_arp_off(60);
        assert_eq!(s.take_arp_midi(0), Some((60, 90)));
        assert_eq!(s.take_arp_midi(1), Some((60, 0)));
        assert_eq!(s.take_arp_midi(2), None);
        assert_eq!(s.take_arp_midi(0), None, "cleared");
    }

    #[test]
    fn switching_away_sends_the_off_of_a_held_key_too() {
        let mut s = SynthLayer::new(48_000.0);
        s.held_keys[60] = true;
        s.arp_active_notes[0] = Some(60);
        s.set_arp_midi(true);
        s.end_switched_off_arp();
        assert_eq!(s.take_arp_midi(0), Some((60, 0)));
    }
}
