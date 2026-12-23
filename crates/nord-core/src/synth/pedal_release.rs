//! How a Synth layer releases the notes a full sustain pedal was holding, at the pedal's lift.

use super::{NotePriority, SynthLayer};

/// Note numbers set in `mask`.
fn notes(mask: u128) -> impl Iterator<Item = u8> {
    (0..128u8).filter(move |&n| mask & (1u128 << n) != 0)
}

impl SynthLayer {
    /// Releases `mask` (one bit per note) when a full sustain pedal is lifted under
    /// `--firmware-sustain-hold`.
    ///
    /// VERIFIED: ARM harness, Mono and Legato, priority Off: the lift releases the voice and does
    /// not return to a key still down, which stays known for later releases. A half pedal,
    /// sostenuto and the Low and High priorities do return (`synth-voice-mode.md` section 5,
    /// `tools/arm_voice_mode.py pedal`). Poly and the arpeggiator release note by note.
    pub(crate) fn release_full_pedal(&mut self, mask: u128) {
        let stays_silent = self.mono
            && self.note_priority == NotePriority::Off
            && !self.arp_consumes_notes()
            && !self.hold_active();
        if !stays_silent {
            notes(mask).for_each(|n| self.note_off(n));
            return;
        }
        for n in notes(mask) {
            self.perf.phys_keys[usize::from(n)] = false;
            self.held_keys[usize::from(n)] = false;
        }
        for voice in &mut self.voices {
            if voice.active && mask & (1u128 << voice.note.min(127)) != 0 {
                voice.gate = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gated notes after 60 (sounding, pedal held) is lifted over a held 67.
    fn after_lift(mono: bool) -> Vec<u8> {
        let mut synth = SynthLayer::new(48_000.0);
        synth.mono = mono;
        synth.note_on(67, 100);
        synth.note_on(60, 100);
        synth.release_full_pedal(1 << 60);
        synth
            .active_voices()
            .filter(|&(_, _, gate, _)| gate)
            .map(|(_, note, _, _)| note)
            .collect()
    }

    #[test]
    fn only_a_mono_layer_leaves_the_held_key_silent() {
        assert_eq!(after_lift(true), [0_u8; 0]);
        assert_eq!(after_lift(false), [67]);
    }
}
