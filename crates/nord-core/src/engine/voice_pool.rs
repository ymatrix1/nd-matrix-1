//! The voice limit the three Synth layers share under `--synth-fw-voice-pool`
//! (`synth/voice_pool.rs`).

use super::*;
use crate::synth::{MAX_SYNTH_VOICES, SYNTH_POOL_VOICES};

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
        if !layers.iter().any(|l| l.fw_voice_pool) {
            return false;
        }
        let arps = layers.iter().filter(|l| l.arp_can_step()).count();
        let sounding: usize = layers.iter().map(|l| l.sounding_voices()).sum();
        let bpm = self.master_clock.bpm;
        let due = layers
            .iter()
            .any(|l| l.arp_can_step() && l.arp_step_due(bpm));
        arps > 0 && (due || sounding + arps * MAX_SYNTH_VOICES > SYNTH_POOL_VOICES)
    }

    /// Cuts what the three layers sound beyond the pool, oldest released first. The switch is
    /// engine wide (`render_opts` sets all three layers): with any layer on, every layer's voices
    /// count and can be cut. Runs at each
    /// engine note-on, so later events of the same instant cannot change the choice, and before
    /// each chunk for arpeggiator and direct notes. Allocation free.
    pub(super) fn limit_synth_pool(&mut self) {
        let layers = [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c];
        if !layers.iter().any(|l| l.fw_voice_pool) {
            return;
        }
        while layers.iter().map(|l| l.sounding_voices()).sum::<usize>() > SYNTH_POOL_VOICES {
            let victim = layers
                .iter()
                .enumerate()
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
