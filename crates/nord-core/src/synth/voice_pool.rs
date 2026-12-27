//! The ARM's synth voice pool (on by default, `--legacy-synth-voice-pool` opts out;
//! `docs/research/synth-voice-pool.md`): layers A, B and C share the voices, sample layers also
//! share the sample records, and a full pool gives up the oldest released note.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// VERIFIED: ARM harness, v1.66: the three Synth layers share 48 voices, 16 on each of three DSP
/// targets, and unison adds none (`tools/arm_voice_pool.py`).
pub const SYNTH_POOL_VOICES: usize = 48;

/// VERIFIED: ARM harness and LLE, v1.66 (`tools/arm_sample_pool.py`, research s2.4): the sample
/// voices of the three layers share 56 records of the sample DSP, on top of the 48 voices. A
/// Sample voice takes [`SynthLayer::records_per_voice`] of them.
pub const SAMPLE_POOL_RECORDS: usize = 56;

/// Age of a note-on: the audio frame it sounds at, then the order within that frame.
pub(crate) type NoteAge = (u64, u64);

/// Which voice goes first is the smaller value: released before held, then the older note-on.
/// VERIFIED: ARM harness, whatever the pitch, the layer or the order of the releases. A key that
/// is up counts as released also while a sustain or sostenuto pedal holds it; under KB Hold it
/// counts as held.
/// The port of those rules: `released_notes_go_first_by_note_on_age_not_release_order`,
/// `a_full_pool_takes_the_oldest_held_note_whatever_its_pitch` and
/// `a_key_the_pedal_holds_goes_first_and_kb_hold_keeps_it_held`.
pub(crate) type VictimRank = (bool, NoteAge);

/// Order of the host's note-ons within one frame. One count for the process, so it holds across
/// layers; only the order within one engine matters, which other engines do not change.
fn next_host_note() -> u64 {
    static NOTE_ONS: AtomicU64 = AtomicU64::new(1);
    NOTE_ONS.fetch_add(1, Ordering::Relaxed)
}

impl SynthLayer {
    /// The age of a note starting now. Arpeggiator notes come from the render, where layers may
    /// run on different threads, so they take no count: the frame orders them, after the host's
    /// notes of that frame, and equal ones by layer (the engine) or slot.
    pub(super) fn note_age(&self) -> NoteAge {
        let order = if self.age_in_render {
            u64::MAX
        } else {
            next_host_note()
        };
        (self.age_frame, order)
    }

    /// Switches the pool law on or off. Allocation free: the storage always holds
    /// [`SYNTH_POOL_VOICES`]; voices past the new limit end.
    pub fn set_fw_voice_pool(&mut self, on: bool) {
        self.fw_voice_pool = on;
        self.end_voices_past_limit();
    }

    /// Ends the voices in slots the layer may no longer use.
    fn end_voices_past_limit(&mut self) {
        let limit = self.voice_limit();
        for voice in &mut self.voices[limit..] {
            voice.active = false;
            voice.gate = false;
        }
    }

    /// This layer takes its voices from the shared pool.
    pub(crate) fn pooled(&self) -> bool {
        self.fw_voice_pool
    }

    /// A `SAMPLES` note with no sample or no zone, under the pool and `sample_silence`: the
    /// firmware starts no voice (D1759). ASSUMED: a Mono layer looks its zone up by the played
    /// key like a Poly one.
    pub(super) fn starts_no_voice(&self, key: u8, velocity: Option<u8>) -> bool {
        self.pooled()
            && self.sample_silence
            && self.osc_mode == SynthOscMode::Sample
            && self
                .sample_sound
                .as_ref()
                .and_then(|s| s.zone_for(key, velocity))
                .is_none()
    }

    /// Sample records one voice of this layer takes, none outside Sample mode. VERIFIED (ARM
    /// harness, `tools/arm_sample_pool.py --unison`; setting 3 also on the LLE): 1 with Unison
    /// off, 2 at settings 1 and 2, 3 at setting 3. ASSUMED: a change of Unison while voices
    /// sound changes what they take.
    pub(crate) fn records_per_voice(&self) -> usize {
        if self.osc_mode != SynthOscMode::Sample {
            return 0;
        }
        match self.unison {
            0 => 1,
            1 | 2 => 2,
            _ => 3,
        }
    }

    /// Sample records the sounding voices of this layer take.
    pub(crate) fn sample_records(&self) -> usize {
        self.sounding_voices() * self.records_per_voice()
    }

    /// Slots a note of this layer may take.
    pub(super) fn voice_limit(&self) -> usize {
        if self.pooled() {
            SYNTH_POOL_VOICES
        } else {
            MAX_SYNTH_VOICES
        }
    }

    /// Voices that still sound. ASSUMED: a voice whose envelope has ended is free. The ARM
    /// harness has no DSP to report that back.
    pub(crate) fn sounding_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    /// The sounding voice this layer gives up first, with its slot.
    pub(crate) fn pool_victim(&self) -> Option<(VictimRank, usize)> {
        let sounding = self.voices.iter().enumerate().filter(|(_, v)| v.active);
        sounding
            .map(|(i, v)| ((v.gate && (!v.key_up || self.hold_active()), v.born), i))
            .min()
    }

    /// The key of `note` came up and a pedal keeps its voices sounding: they are first in line
    /// like released ones. The lift is recorded under KB Hold too, which [`Self::pool_victim`]
    /// reads as held while it is on. An arpeggio releases its own voices.
    pub(crate) fn mark_key_up(&mut self, note: u8) {
        if self.arp_consumes_notes() {
            return;
        }
        for voice in self.voices.iter_mut().filter(|v| v.note == note) {
            voice.key_up = true;
        }
    }

    /// Ends the voice in `slot` for a note of another layer (the ARM's key status `0x0c`).
    /// ASSUMED: a cut without a fade; what the DSP does with the status is not traced.
    pub(crate) fn kill_voice(&mut self, slot: usize) {
        self.voices[slot].active = false;
        self.voices[slot].gate = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pooled() -> SynthLayer {
        let mut synth = SynthLayer::new(48_000.0);
        synth.set_fw_voice_pool(true);
        synth
    }

    /// A looped tone, so a `SAMPLES` layer has something to play.
    fn load_tone(synth: &mut SynthLayer) {
        let pcm = [0.25; 256];
        let sound = SynthSampleSound::new_synthetic("t", 60, &pcm, 48_000.0, Some((0, 256)), 0);
        synth.load_sample(Some(std::sync::Arc::new(sound)));
    }

    fn notes(synth: &SynthLayer) -> Vec<u8> {
        synth.active_voices().map(|(_, n, _, _)| n).collect()
    }

    #[test]
    fn one_layer_holds_the_whole_pool() {
        let mut synth = pooled();
        for n in 0..48 {
            synth.note_on(24 + n, 90);
        }
        assert_eq!(synth.sounding_voices(), SYNTH_POOL_VOICES);
        synth.set_fw_voice_pool(false);
        assert_eq!(synth.sounding_voices(), MAX_SYNTH_VOICES);
        // switching never resizes the storage (the plugin switches on the audio thread)
        assert_eq!(synth.voices.len(), SYNTH_POOL_VOICES);
    }

    #[test]
    fn a_full_pool_takes_the_oldest_held_note_whatever_its_pitch() {
        let mut synth = pooled();
        for n in (24..72).rev() {
            synth.note_on(n, 90);
        }
        synth.note_on(90, 90);
        assert!(!notes(&synth).contains(&71) && notes(&synth).contains(&24));
    }

    #[test]
    fn released_notes_go_first_by_note_on_age_not_release_order() {
        let mut synth = pooled();
        for n in 24..72 {
            synth.note_on(n, 90);
        }
        synth.note_off(40);
        synth.note_off(30);
        synth.note_on(90, 90);
        assert!(!notes(&synth).contains(&30) && notes(&synth).contains(&40));
    }

    #[test]
    fn a_key_the_pedal_holds_goes_first_and_kb_hold_keeps_it_held() {
        for (kb_hold, cut) in [(false, 30), (true, 24)] {
            let mut synth = pooled();
            synth.perf.kb_hold = kb_hold;
            for n in 24..72 {
                synth.note_on(n, 90);
            }
            synth.mark_key_up(30);
            synth.note_on(90, 90);
            assert!(!notes(&synth).contains(&cut), "kb_hold {kb_hold}");
        }
    }

    #[test]
    fn switching_kb_hold_while_a_pedal_holds_changes_which_voice_goes() {
        for (at_lift, after, cut) in [(true, false, 30), (false, true, 24)] {
            let mut synth = pooled();
            synth.perf.kb_hold = at_lift;
            for n in 24..72 {
                synth.note_on(n, 90);
            }
            synth.mark_key_up(30);
            synth.perf.kb_hold = after;
            synth.note_on(90, 90);
            assert!(
                !notes(&synth).contains(&cut),
                "kb_hold {at_lift} then {after}"
            );
        }
    }

    #[test]
    fn a_struck_again_key_takes_a_new_voice() {
        let mut synth = pooled();
        for _ in 0..3 {
            synth.note_on(60, 90);
            synth.note_off(60);
        }
        assert_eq!(notes(&synth), [60, 60, 60]);
    }

    #[test]
    fn a_new_layer_runs_the_pool_and_a_legacy_layer_keeps_one_voice_a_key() {
        let strikes = |mut synth: SynthLayer| {
            for _ in 0..3 {
                synth.note_on(60, 90);
                synth.note_off(60);
            }
            synth.sounding_voices()
        };
        assert_eq!(strikes(SynthLayer::new(48_000.0)), 3);
        assert_eq!(strikes(SynthLayer::legacy(48_000.0)), 1);
    }

    #[test]
    fn a_sample_layer_takes_pool_voices_like_any_other() {
        let mut synth = pooled();
        synth.osc_mode = SynthOscMode::Sample;
        load_tone(&mut synth);
        assert_eq!(synth.voice_limit(), SYNTH_POOL_VOICES);
        for _ in 0..3 {
            synth.note_on(60, 90);
            synth.note_off(60);
        }
        assert_eq!(synth.sounding_voices(), 3);
    }

    #[test]
    fn only_a_sample_voice_takes_records_and_unison_takes_more() {
        let mut synth = pooled();
        load_tone(&mut synth);
        synth.note_on(60, 90);
        assert_eq!(synth.sample_records(), 0);
        synth.osc_mode = SynthOscMode::Sample;
        for (unison, records) in [(0, 1), (1, 2), (2, 2), (3, 3)] {
            synth.unison = unison;
            assert_eq!(synth.sample_records(), records, "unison {unison}");
        }
    }

    #[test]
    fn a_sample_note_with_nothing_to_play_takes_no_voice() {
        for (silence, mono, voices) in [(true, false, 0), (true, true, 0), (false, false, 1)] {
            let mut synth = pooled();
            synth.osc_mode = SynthOscMode::Sample;
            synth.sample_silence = silence;
            synth.mono = mono;
            synth.note_on(60, 90);
            assert_eq!(synth.sounding_voices(), voices, "{silence} {mono}");
        }
    }

    #[test]
    fn an_arpeggio_step_keeps_the_voice_of_its_note() {
        let mut synth = pooled();
        synth.arp_mode = crate::synth::ArpMode::Up;
        synth.note_on(60, 90);
        for _ in 0..3 * 48_000 {
            synth.render_voices();
        }
        assert_eq!(notes(&synth), [60]);
    }

    #[test]
    fn arpeggio_ages_follow_the_frame_not_the_render_order() {
        let layer = |frame: u64| {
            let mut s = SynthLayer::new(48_000.0);
            s.arp_mode = crate::synth::ArpMode::Up;
            s.age_frame = frame;
            s.note_on(60, 90);
            s
        };
        let (mut late, mut early) = (layer(63), layer(0));
        // the later note renders first, as a worker thread may do
        let ages = [&mut late, &mut early].map(|s| {
            let start = s.age_frame;
            while s.sounding_voices() == 0 {
                s.render_voices();
                assert!(s.age_frame - start < 48_000, "no arpeggio step");
            }
            let (rank, _) = s.pool_victim().unwrap();
            assert_eq!(rank.1, (s.age_frame - 1, u64::MAX));
            rank.1
        });
        assert!(ages[1] < ages[0]);
    }
}
