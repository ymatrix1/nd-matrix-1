//! MIDI channel mode messages: All Notes Off (CC123) and All Sound Off (CC120).
//! Spec: `docs/specs/midi-and-control.md` section 3.1. Both run on the audio path: no allocation.

use super::*;

impl Stage4Engine {
    /// CC123: a Note Off for every key `channel` holds. The sustain, sostenuto and KB Hold rules
    /// apply as to any key release, and a key another channel also holds stays down. With no
    /// pedal down it also damps the Piano notes ringing on keys without a damper, on the layers
    /// `channel` plays.
    pub(super) fn all_notes_off(&mut self, channel: u8) {
        let plays = [LayerId::PianoA, LayerId::PianoB].map(|layer| {
            self.note_hold_counts[usize::from(channel)]
                .iter()
                .any(|counts| counts[layer as usize] > 0)
                || self.route_for(layer, channel).is_some()
        });
        for note in 0..128u8 {
            while self.note_hold_counts[usize::from(channel)][usize::from(note)] != [0; 7] {
                self.handle_note_off(channel, note);
            }
        }
        for (piano, plays) in [&mut self.piano_a, &mut self.piano_b]
            .into_iter()
            .zip(plays)
        {
            if plays && !piano.damper_pedal_down && !piano.sostenuto_pedal_down {
                piano.damp_top_keys();
            }
        }
    }

    /// CC120: cuts the voices of every layer `channel` plays (or still holds a key on), whatever
    /// the pedals hold and including release tails. Voices carry no channel, so a layer is cut as
    /// a whole. Effect tails (delay, reverb) ring out.
    pub(super) fn all_sound_off(&mut self, channel: u8) {
        for layer in LayerId::ALL {
            let idx = layer as usize;
            let held = self.note_hold_counts[usize::from(channel)]
                .iter()
                .any(|counts| counts[idx] > 0);
            if !held && self.route_for(layer, channel).is_none() {
                continue;
            }
            for counts in self.note_hold_counts.iter_mut().flatten() {
                counts[idx] = 0;
            }
            self.pedals.held[idx] = 0;
            self.pedals.sost_captured[idx] = 0;
            for note in 0..128u8 {
                self.cancel_pending_organ(layer, note);
            }
            if let Some(i) = self.extern_index(layer) {
                self.extern_all_notes_off(i);
                // without the arpeggiator path the layer holds nothing
                if !self.extern_out.arp() {
                    continue;
                }
            }
            match layer {
                LayerId::OrganA => self.organ_a.cut_voices(),
                LayerId::OrganB => self.organ_b.cut_voices(),
                LayerId::PianoA => self.piano_a.cut_voices(),
                LayerId::PianoB => self.piano_b.cut_voices(),
                LayerId::SynthA => self.synth_a.cut_voices(),
                LayerId::SynthB => self.synth_b.cut_voices(),
                LayerId::SynthC => self.synth_c.cut_voices(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::{LayerId, Stage4Engine};
    use crate::midi::{cc, MidiEvent};

    const LAYERS: [LayerId; 3] = [LayerId::OrganA, LayerId::PianoA, LayerId::SynthA];

    fn engine() -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        for layer in LAYERS {
            e.scene.scene_1_mask |= 1 << layer as u8;
            e.pedals.sustped[layer as usize] = true;
        }
        e.synth_a.release_sec = 4.0;
        e
    }

    fn note_on(e: &mut Stage4Engine, channel: u8, note: u8) {
        e.handle_midi(MidiEvent::NoteOn {
            channel,
            note,
            velocity: 100,
        });
    }

    fn control(e: &mut Stage4Engine, channel: u8, controller: u8, value: u8) {
        e.handle_midi(MidiEvent::ControlChange {
            channel,
            controller,
            value,
        });
    }

    fn peak(mut frame: impl FnMut() -> [f32; 2], skip: usize, take: usize) -> f32 {
        for _ in 0..skip {
            frame();
        }
        (0..take).fold(0.0, |peak, _| {
            let [l, r] = frame();
            f32::max(peak, l.abs().max(r.abs()))
        })
    }

    /// Peak of Organ A, Piano A and Synth A, each rendered on its own (no effects), over 100 ms
    /// after `skip` frames.
    fn peaks(e: &mut Stage4Engine, skip: usize) -> [f32; 3] {
        [
            peak(|| e.organ_a.render_frame(), skip, 4800),
            peak(|| e.piano_a.render_frame(), skip, 4800),
            peak(|| e.synth_a.render_frame(), skip, 4800),
        ]
    }

    fn assert_silent(peaks: [f32; 3]) {
        assert!(peaks.iter().all(|&p| p < 1e-4), "still sounding: {peaks:?}");
    }

    fn assert_sounding(peaks: [f32; 3]) {
        assert!(peaks.iter().all(|&p| p > 1e-3), "silent: {peaks:?}");
    }

    #[test]
    fn all_notes_off_releases_the_held_keys() {
        let mut e = engine();
        e.synth_a.release_sec = 0.01;
        note_on(&mut e, 0, 60);
        note_on(&mut e, 0, 64);
        assert_sounding(peaks(&mut e, 0));
        control(&mut e, 0, cc::ALL_NOTES_OFF, 0);
        assert_eq!(e.note_recipients_for_test(0, 60), 0);
        assert_eq!(e.note_recipients_for_test(0, 64), 0);
        assert_silent(peaks(&mut e, 96_000));
    }

    #[test]
    fn all_notes_off_leaves_the_notes_to_the_sustain_pedal() {
        let mut e = engine();
        e.synth_a.release_sec = 0.01;
        // The release of the pedal is heard: only the notes are measured here.
        e.piano_a.pedal_noise_enabled = false;
        control(&mut e, 0, cc::SUSTAIN_PEDAL, 127);
        note_on(&mut e, 0, 60);
        control(&mut e, 0, cc::ALL_NOTES_OFF, 0);
        assert_eq!(e.note_recipients_for_test(0, 60), 0);
        assert_sounding(peaks(&mut e, 4800));
        control(&mut e, 0, cc::SUSTAIN_PEDAL, 0);
        assert_silent(peaks(&mut e, 96_000));
    }

    #[test]
    fn all_notes_off_damps_the_ringing_top_notes() {
        let mut e = engine();
        e.piano_a
            .set_sound(Some(crate::piano::top_keys::tests::top_sound()));
        e.piano_a.note_on(96, 100);
        e.piano_a.note_off(96);
        assert!(e.piano_a.ringing_voices(96) > 0);
        control(&mut e, 0, cc::ALL_NOTES_OFF, 0);
        assert_eq!(e.piano_a.ringing_voices(96), 0);
    }

    #[test]
    fn all_notes_off_keeps_a_top_key_another_channel_holds() {
        let mut e = engine();
        e.scene.scene_1_mask |= 1 << LayerId::PianoA as u8;
        e.set_layer_channel(LayerId::PianoA, Some(2));
        e.piano_a
            .set_sound(Some(crate::piano::top_keys::tests::top_sound()));
        // Held on the layer's own channel (2, zero based 1); All Notes Off on channel 1.
        note_on(&mut e, 1, 96);
        let held = e.piano_a.ringing_voices(96);
        assert!(held > 0);
        control(&mut e, 0, cc::ALL_NOTES_OFF, 0);
        assert_eq!(e.piano_a.ringing_voices(96), held);
    }

    #[test]
    fn all_notes_off_acts_only_on_its_channel() {
        let mut e = engine();
        e.set_layer_channel(LayerId::SynthA, Some(2));
        note_on(&mut e, 0, 60);
        note_on(&mut e, 1, 60);
        control(&mut e, 1, cc::ALL_NOTES_OFF, 0);
        assert_eq!(e.note_recipients_for_test(1, 60), 0);
        assert_ne!(e.note_recipients_for_test(0, 60), 0);
    }

    #[test]
    fn all_sound_off_cuts_held_and_pedalled_voices() {
        let mut e = engine();
        control(&mut e, 0, cc::SUSTAIN_PEDAL, 127);
        note_on(&mut e, 0, 60);
        note_on(&mut e, 0, 64);
        e.handle_midi(MidiEvent::NoteOff {
            channel: 0,
            note: 64,
            velocity: 0,
        });
        assert_sounding(peaks(&mut e, 0));
        control(&mut e, 0, cc::ALL_SOUND_OFF, 0);
        assert_eq!(e.note_recipients_for_test(0, 60), 0);
        assert_silent(peaks(&mut e, 0));
        // The pedal is still down and a new key sounds again.
        note_on(&mut e, 0, 67);
        assert_sounding(peaks(&mut e, 0));
    }

    #[test]
    fn all_sound_off_cuts_release_tails() {
        let mut e = engine();
        note_on(&mut e, 0, 60);
        peaks(&mut e, 0);
        e.handle_midi(MidiEvent::NoteOff {
            channel: 0,
            note: 60,
            velocity: 0,
        });
        control(&mut e, 0, cc::ALL_SOUND_OFF, 0);
        assert_silent(peaks(&mut e, 0));
    }

    #[test]
    fn all_sound_off_leaves_layers_of_other_channels() {
        let mut e = engine();
        e.set_layer_channel(LayerId::SynthA, Some(2));
        note_on(&mut e, 0, 60);
        note_on(&mut e, 1, 60);
        control(&mut e, 1, cc::ALL_SOUND_OFF, 0);
        let [organ, piano, synth] = peaks(&mut e, 0);
        assert!(organ > 1e-3 && piano > 1e-3, "{organ} {piano}");
        assert!(synth < 1e-4, "{synth}");
    }
}
