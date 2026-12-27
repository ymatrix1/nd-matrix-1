//! Envelope times edited after a program load (panel, host parameter, GROUP copy).
//!
//! A loaded program plays its stored envelope knobs (`strip_knobs`), not the panel times, so a
//! later edit of a time has to move the knob it belongs to.

use super::{StripKnobs, SynthLayer};
use crate::cbin::env_knob_for;

impl SynthLayer {
    /// The panel envelope times in the order amp A, D, R, filter A, D, R.
    fn env_secs(&self) -> [f32; 6] {
        [
            self.attack_sec,
            self.decay_sec,
            self.release_sec,
            self.filter_env_attack_sec,
            self.filter_env_decay_sec,
            self.filter_env_release_sec,
        ]
    }

    /// Records the times of the program just loaded, the ones its stored knobs stand for.
    pub(crate) fn mark_envelopes_loaded(&mut self) {
        self.loaded_env_secs = Some(self.env_secs());
    }

    /// `stored` with every knob whose time was edited since the load moved to the knob a Store
    /// would write for the new time, so a live edit plays like store and reload. Unedited knobs,
    /// and layers that were not loaded from a program, are returned as they are.
    ///
    /// VERIFIED: knob to rate index and knob to displayed time are the program's own laws
    /// (`fw_knob_laws.rs`, `cbin::env_knob_for`); checked by
    /// `rate_knobs_are_the_top_byte_minus_64_for_every_adr_id`. ASSUMED: the instrument has no
    /// "time" edit, only the knob; a time between two knobs takes the nearest one.
    pub(super) fn edited_knobs(&self, mut stored: StripKnobs) -> StripKnobs {
        let Some(loaded) = self.loaded_env_secs else {
            return stored;
        };
        let now = self.env_secs();
        let (amp, filter) = (&mut stored.amp, &mut stored.filter);
        let slots = [
            &mut amp.attack,
            &mut amp.decay,
            &mut amp.release,
            &mut filter.attack,
            &mut filter.decay,
            &mut filter.release,
        ];
        for (i, knob) in slots.into_iter().enumerate() {
            if now[i] != loaded[i] {
                *knob = env_knob_for(i % 3, now[i] * 1000.0, *knob);
            }
        }
        stored
    }

    /// Level the amp decay stops at: a loaded program that stores Hold carries sustain 1, which an
    /// edited, finite decay has to drop (the Amp envelope is an ADR; Hold is knob 127).
    pub(super) fn amp_decay_floor(&self) -> f32 {
        match self.loaded_env_secs {
            Some(loaded) if loaded[1] != self.decay_sec => 0.0,
            _ => self.sustain_level,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::SynthLayerDecoded;
    use crate::morph::MorphParameter;
    use crate::synth::{EnvKnobs, StripKnobs};

    /// A layer as a program load leaves it: amp attack knob 0, decay Hold.
    fn loaded() -> SynthLayer {
        let knobs = EnvKnobs {
            attack: 0,
            decay: 127,
            release: 40,
        };
        let dec = SynthLayerDecoded {
            enabled: true,
            env_attack_ms: 0.5,
            env_decay_ms: 45_000.0,
            env_release_ms: 144.0,
            knobs: Some(StripKnobs {
                amp: knobs,
                filter: knobs,
            }),
            ..Default::default()
        };
        let mut s = SynthLayer::new(48_000.0);
        let mut cutoff = MorphParameter::new(0.0);
        crate::synth_params::apply_decoded_layer(&mut s, &mut cutoff, &dec);
        s
    }

    fn peak(s: &mut SynthLayer, frames: usize) -> f32 {
        (0..frames)
            .map(|_| s.render_frame()[0].abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn unedited_and_hand_built_layers_keep_their_knobs() {
        let s = loaded();
        let stored = s.strip_knobs.unwrap();
        assert_eq!(s.edited_knobs(stored), stored);
        let mut hand = SynthLayer::new(48_000.0);
        hand.attack_sec = 3.0;
        assert_eq!(hand.edited_knobs(stored), stored);
    }

    #[test]
    fn only_the_edited_stage_moves() {
        let mut s = loaded();
        let stored = s.strip_knobs.unwrap();
        s.filter_env_release_sec = 45.0;
        let got = s.edited_knobs(stored);
        assert_eq!(got.amp, stored.amp);
        assert_eq!(got.filter.attack, stored.filter.attack);
        assert_eq!(got.filter.release, 127);
    }

    #[test]
    fn a_longer_attack_on_a_loaded_program_is_heard() {
        let (mut stored, mut edited) = (loaded(), loaded());
        edited.attack_sec = 3.0;
        stored.note_on(60, 100);
        edited.note_on(60, 100);
        let (a, b) = (peak(&mut stored, 4_800), peak(&mut edited, 4_800));
        assert!(b < 0.25 * a, "stored {a}, edited {b}");
    }

    #[test]
    fn a_short_decay_on_a_held_program_falls_to_silence() {
        let (mut stored, mut edited) = (loaded(), loaded());
        edited.decay_sec = 0.05;
        stored.note_on(60, 100);
        edited.note_on(60, 100);
        peak(&mut stored, 48_000);
        peak(&mut edited, 48_000);
        let (a, b) = (peak(&mut stored, 4_800), peak(&mut edited, 4_800));
        assert!(b < 0.01 * a, "stored {a}, edited {b}");
    }
}
