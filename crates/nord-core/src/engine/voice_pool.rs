//! The voice and sample record limits the three Synth layers share
//! (`synth/voice_pool.rs`).

use super::*;
use crate::synth::{SAMPLE_POOL_RECORDS, SYNTH_POOL_VOICES};

impl Stage4Engine {
    /// Moves the age base past a rendered chunk and hands it to the three layers, also to those
    /// that did not render, so the notes of every path compare.
    pub(super) fn stamp_synth_frame(&mut self, frames: usize) {
        self.synth_pool_frame += frames as u64;
        for layer in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
            layer.age_frame = self.synth_pool_frame;
        }
    }

    /// An arpeggio starts voices while the layers render, after [`Self::limit_synth_pool`] ran.
    /// True when that could pass the pool: the range then renders frame by frame, so the cut falls
    /// on the next frame whatever the block length is. A range holds one step per layer, a step is
    /// far longer than a block, unless one is already due: a faster rate leaves several, which
    /// fire on consecutive frames.
    pub(super) fn pool_needs_single_frames(&self) -> bool {
        let layers = [&self.synth_a, &self.synth_b, &self.synth_c];
        if !layers.iter().any(|l| l.pooled()) {
            return false;
        }
        let pooled = || layers.iter().filter(|l| l.pooled());
        let arps = pooled().filter(|l| l.arp_can_step()).count();
        let sounding: usize = pooled().map(|l| l.sounding_voices()).sum();
        let bpm = self.master_clock.bpm;
        let due = pooled().any(|l| l.arp_can_step() && l.arp_step_due(bpm));
        let step: usize = pooled().map(|l| l.arp_step_voices()).sum();
        let records: usize = pooled()
            .map(|l| l.sample_records() + l.arp_step_voices() * l.records_per_voice())
            .sum();
        let over = sounding + step > SYNTH_POOL_VOICES || records > SAMPLE_POOL_RECORDS;
        arps > 0 && (due || over)
    }

    /// Cuts what the three layers sound beyond the pool, oldest released first. The switch is
    /// engine wide (`render_opts` sets all three layers): with any layer on, every layer's voices
    /// count and can be cut. Past 48 voices any voice goes; past 56 sample records only a Sample
    /// voice does. VERIFIED (ARM harness, `tools/arm_sample_pool.py`, research s2.4; test
    /// `short_records_cut_a_sample_voice_and_keep_the_older_analog_one`): an older analog voice
    /// stays when only the records run out. Runs at each engine note-on, so later events of the same instant
    /// cannot change the choice, and before each chunk for arpeggiator and direct notes.
    /// Allocation free.
    pub(super) fn limit_synth_pool(&mut self) {
        let layers = [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c];
        loop {
            let pooled = || layers.iter().filter(|l| l.pooled());
            let voices: usize = pooled().map(|l| l.sounding_voices()).sum();
            let records: usize = pooled().map(|l| l.sample_records()).sum();
            let full = voices > SYNTH_POOL_VOICES;
            if !full && records <= SAMPLE_POOL_RECORDS {
                return;
            }
            let victim = layers
                .iter()
                .enumerate()
                .filter(|(_, l)| l.pooled() && (full || l.records_per_voice() > 0))
                .filter_map(|(i, l)| l.pool_victim().map(|(rank, slot)| (rank, i, slot)))
                .min();
            let Some((_, i, slot)) = victim else {
                return;
            };
            layers[i].kill_voice(slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::MAX_SYNTH_VOICES;

    const LAYERS: [LayerId; 3] = [LayerId::SynthA, LayerId::SynthB, LayerId::SynthC];

    fn sounding(e: &Stage4Engine) -> [usize; 3] {
        [&e.synth_a, &e.synth_b, &e.synth_c].map(|l| l.sounding_voices())
    }

    fn chord(pool: bool, keys: u8) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        for layer in [&mut e.synth_a, &mut e.synth_b, &mut e.synth_c] {
            layer.set_fw_voice_pool(pool);
        }
        for note in 0..keys {
            for id in LAYERS {
                e.layer_note_on(id, 36 + note, 90, NoteRoute::Global, 1.0);
            }
        }
        e.render_frame();
        e
    }

    #[test]
    fn an_arpeggio_asks_for_single_frames_only_near_the_pool_limit() {
        let mut e = chord(true, 0);
        for note in 0..30 {
            e.layer_note_on(LayerId::SynthA, 36 + note, 90, NoteRoute::Global, 1.0);
        }
        for layer in [&mut e.synth_b, &mut e.synth_c] {
            layer.arp_mode = crate::synth::ArpMode::Up;
        }
        e.layer_note_on(LayerId::SynthB, 60, 90, NoteRoute::Global, 1.0);
        e.layer_note_on(LayerId::SynthC, 67, 90, NoteRoute::Global, 1.0);
        // 30 sounding and one step each: 32 fit, so the block renders in one pass
        assert!(!e.pool_needs_single_frames());
    }

    /// A looped tone, so a `SAMPLES` layer has something to play. Ends the layer's voices.
    fn load_tone(layer: &mut crate::synth::SynthLayer) {
        let pcm = [0.25; 256];
        let sound = crate::synth::SynthSampleSound::new_synthetic(
            "t",
            60,
            &pcm,
            48_000.0,
            Some((0, 256)),
            0,
        );
        layer.load_sample(Some(std::sync::Arc::new(sound)));
    }

    fn sample_layers(e: &mut Stage4Engine, unison: u8, ids: &[LayerId]) {
        for id in ids {
            let layer = match id {
                LayerId::SynthA => &mut e.synth_a,
                LayerId::SynthB => &mut e.synth_b,
                _ => &mut e.synth_c,
            };
            layer.osc_mode = crate::synth::SynthOscMode::Sample;
            layer.unison = unison;
            if layer.loaded_sample_name().is_none() {
                load_tone(layer);
            }
        }
    }

    fn notes(layer: &crate::synth::SynthLayer) -> Vec<u8> {
        layer.active_voices().map(|(_, n, _, _)| n).collect()
    }

    fn play(e: &mut Stage4Engine, keys: std::ops::Range<u8>, ids: &[LayerId]) {
        for note in keys {
            for &id in ids {
                e.layer_note_on(id, note, 90, NoteRoute::Global, 1.0);
            }
        }
    }

    #[test]
    fn a_sample_layer_cuts_its_oldest_note_on_the_forty_ninth_key() {
        let mut e = chord(true, 0);
        sample_layers(&mut e, 0, &[LayerId::SynthA]);
        play(&mut e, 24..72, &[LayerId::SynthA]);
        assert_eq!(sounding(&e), [48, 0, 0]);
        play(&mut e, 72..73, &[LayerId::SynthA]);
        assert_eq!(sounding(&e), [48, 0, 0]);
        assert!(!notes(&e.synth_a).contains(&24) && notes(&e.synth_a).contains(&25));
    }

    #[test]
    fn sample_and_analog_layers_share_the_voices() {
        let mut e = chord(true, 0);
        sample_layers(&mut e, 0, &[LayerId::SynthA, LayerId::SynthB]);
        play(&mut e, 36..53, &LAYERS);
        assert_eq!(sounding(&e), [16, 16, 16]);
        assert!(!notes(&e.synth_c).contains(&36));
    }

    #[test]
    fn unison_fills_the_sample_records_before_the_voices() {
        for (unison, keys) in [(1, 28), (2, 28), (3, 18)] {
            let mut e = chord(true, 0);
            sample_layers(&mut e, unison, &[LayerId::SynthA]);
            play(&mut e, 24..24 + keys, &[LayerId::SynthA]);
            assert!(notes(&e.synth_a).contains(&24), "unison {unison}");
            play(&mut e, 90..91, &[LayerId::SynthA]);
            assert_eq!(sounding(&e)[0], usize::from(keys), "unison {unison}");
            assert!(!notes(&e.synth_a).contains(&24), "unison {unison}");
        }
    }

    #[test]
    fn a_sample_note_without_its_sample_cuts_nothing() {
        let mut e = chord(true, 0);
        play(&mut e, 24..72, &[LayerId::SynthA]);
        e.synth_b.osc_mode = crate::synth::SynthOscMode::Sample;
        play(&mut e, 72..73, &[LayerId::SynthB]);
        e.render_frame();
        assert_eq!(sounding(&e), [48, 0, 0]);
        assert!(notes(&e.synth_a).contains(&24));
    }

    #[test]
    fn short_records_cut_a_sample_voice_and_keep_the_older_analog_one() {
        let mut e = chord(true, 0);
        sample_layers(&mut e, 3, &[LayerId::SynthB]);
        play(&mut e, 36..55, &[LayerId::SynthA, LayerId::SynthB]);
        assert_eq!(sounding(&e), [19, 18, 0]);
        assert!(notes(&e.synth_a).contains(&36));
        assert!(!notes(&e.synth_b).contains(&36));
    }

    #[test]
    fn a_released_sample_note_is_cut_before_older_held_ones() {
        let mut e = chord(true, 0);
        sample_layers(&mut e, 3, &[LayerId::SynthA]);
        e.synth_a.release_sec = 5.0;
        play(&mut e, 24..42, &[LayerId::SynthA]);
        e.layer_note_off(LayerId::SynthA, 30);
        play(&mut e, 90..91, &[LayerId::SynthA]);
        assert!(!notes(&e.synth_a).contains(&30) && notes(&e.synth_a).contains(&24));
    }

    #[test]
    fn raising_unison_on_held_notes_cuts_down_to_the_records() {
        let mut e = chord(true, 0);
        sample_layers(&mut e, 0, &[LayerId::SynthA]);
        play(&mut e, 24..64, &[LayerId::SynthA]);
        e.synth_a.unison = 3;
        e.render_frame();
        assert_eq!(sounding(&e), [18, 0, 0]);
    }

    #[test]
    fn without_the_pool_a_sample_layer_keeps_sixteen_voices() {
        let mut e = chord(false, 0);
        sample_layers(&mut e, 3, &[LayerId::SynthA]);
        play(&mut e, 24..48, &[LayerId::SynthA]);
        e.render_frame();
        assert_eq!(sounding(&e), [MAX_SYNTH_VOICES, 0, 0]);
    }

    #[test]
    fn a_note_the_sustain_pedal_holds_is_cut_before_an_older_held_one() {
        use crate::midi::{cc, MidiEvent};
        let mut e = chord(true, 0);
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller: cc::SUSTAIN_PEDAL,
            value: 127,
        });
        for note in 24..72 {
            e.layer_note_on(LayerId::SynthA, note, 90, NoteRoute::Global, 1.0);
        }
        e.release_or_hold(LayerId::SynthA, 30);
        assert_eq!(e.synth_a.gated_voices(), 48, "the pedal holds key 30");
        e.layer_note_on(LayerId::SynthA, 90, 90, NoteRoute::Global, 1.0);
        e.render_frame();
        let notes: Vec<u8> = e.synth_a.active_voices().map(|(_, n, _, _)| n).collect();
        assert!(notes.contains(&24), "{notes:?}");
        assert!(!notes.contains(&30), "{notes:?}");
    }

    #[test]
    fn a_switch_to_sample_mode_keeps_the_voices_the_records_hold() {
        let mut e = chord(true, 0);
        load_tone(&mut e.synth_a);
        play(&mut e, 24..72, &[LayerId::SynthA]);
        e.render_frame();
        // as the panel and the plugin write it
        sample_layers(&mut e, 0, &[LayerId::SynthA]);
        e.render_frame();
        assert_eq!(sounding(&e), [48, 0, 0]);
    }

    #[test]
    fn a_later_event_of_the_same_instant_does_not_change_which_note_is_cut() {
        let mut e = chord(true, 0);
        for note in 0..24 {
            e.layer_note_on(LayerId::SynthA, 36 + note, 90, NoteRoute::Global, 1.0);
            e.layer_note_on(LayerId::SynthB, 36 + note, 90, NoteRoute::Global, 1.0);
        }
        e.layer_note_on(LayerId::SynthC, 90, 90, NoteRoute::Global, 1.0);
        // no render in between: the oldest held voice is already gone when the key lifts
        e.layer_note_off(LayerId::SynthB, 59);
        assert_eq!(sounding(&e), [23, 24, 1]);
    }

    #[test]
    fn direct_notes_of_another_layer_are_the_newest_too() {
        let mut e = chord(true, 0);
        for note in 0..48 {
            e.synth_a.note_on(24 + note, 90);
        }
        for note in [90, 91] {
            e.synth_b.note_on(note, 90);
            e.render_frame();
        }
        assert_eq!(sounding(&e), [46, 2, 0]);
    }

    #[test]
    fn an_arpeggio_note_on_a_full_pool_takes_an_older_voice() {
        let mut e = chord(true, 0);
        for note in 0..48 {
            e.synth_a.note_on(24 + note, 90);
        }
        e.scene.scene_1_mask = (1 << LayerId::SynthA as u8) | (1 << LayerId::SynthB as u8);
        e.synth_b.arp_mode = crate::synth::ArpMode::Up;
        e.synth_b.note_on(90, 90);
        // until the first step has sounded and the next block has applied the limit
        for _ in 0..48_000 {
            e.render_frame();
            if e.synth_b.sounding_voices() > 0 && sounding(&e).iter().sum::<usize>() <= 48 {
                break;
            }
        }
        assert_eq!(sounding(&e), [47, 1, 0]);
    }

    #[test]
    fn a_full_pool_under_an_arpeggio_renders_the_same_at_any_block_length() {
        let render = |block: usize| {
            let mut e = chord(true, 0);
            for note in 0..48 {
                e.synth_a.note_on(24 + note, 90);
            }
            e.scene.scene_1_mask = (1 << LayerId::SynthA as u8) | (1 << LayerId::SynthB as u8);
            e.synth_b.arp_mode = crate::synth::ArpMode::Up;
            e.synth_b.note_on(90, 90);
            let mut out = Vec::new();
            // past the first arpeggio step, which starts a voice inside a block
            while out.len() < 13_000 {
                let mut frames = vec![[0.0; 4]; block];
                e.render_chunk(&mut frames);
                out.extend(frames.iter().map(|f| f.map(f32::to_bits)));
            }
            assert_eq!(e.synth_b.sounding_voices(), 1, "the arpeggio stepped");
            out.truncate(13_000);
            out
        };
        let (want, got) = (render(1), render(64));
        assert_eq!(got.iter().zip(&want).position(|(a, b)| a != b), None);
    }

    #[test]
    fn steps_left_due_by_a_rate_change_render_the_same_at_any_block_length() {
        let render = |block: usize| {
            let mut e = chord(true, 0);
            for note in 0..32 {
                e.synth_a.note_on(24 + note, 90);
            }
            e.scene.scene_1_mask = (1 << LayerId::SynthA as u8) | (1 << LayerId::SynthB as u8);
            e.synth_b.arp_mode = crate::synth::ArpMode::Poly;
            e.synth_b.arp_rate_bpm = 16.0;
            e.synth_b.release_sec = 8.0;
            e.synth_b.attack_sec = 0.0;
            // this envelope keeps a voice released after one frame, the default one drops it
            e.synth_b.chain = crate::synth::SynthChain::Legacy;
            e.synth_b.perf.kb_sync = false;
            (70..86).for_each(|note| e.synth_b.note_on(note, 90));
            let mut out = Vec::new();
            let mut run = |e: &mut Stage4Engine, total: usize| {
                let mut left = total;
                while left > 0 {
                    let mut frames = vec![[0.0; 4]; block.min(left)];
                    left -= frames.len();
                    e.render_chunk(&mut frames);
                    out.extend(frames.iter().map(|f| f.map(f32::to_bits)));
                }
            };
            // one second builds up time that the faster rate turns into many due steps
            run(&mut e, 48_000);
            e.synth_b.arp_rate_bpm = 1200.0;
            run(&mut e, 640);
            assert_eq!(sounding(&e), [32, 16, 0]);
            out
        };
        let (want, got) = (render(1), render(64));
        assert_eq!(got.iter().zip(&want).position(|(a, b)| a != b), None);
    }

    #[test]
    fn three_layers_share_the_pool_and_lose_the_oldest_note() {
        let e = chord(true, 17);
        assert_eq!(sounding(&e), [16, 16, 16]);
        for layer in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert!(layer.active_voices().all(|(_, n, _, _)| n != 36));
        }
    }

    #[test]
    fn without_the_switch_each_layer_keeps_its_own_sixteen() {
        assert_eq!(sounding(&chord(false, 16)), [16, 16, 16]);
        assert_eq!(sounding(&chord(true, 16)), [16, 16, 16]);
    }
}
