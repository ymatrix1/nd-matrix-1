//! Which of the firmware's voice channels the next synth note takes, over layers A, B and C
//! (`synth/voice_channels.rs`, opt-in `--synth-voice-channels`).

use super::*;
use crate::synth::{ChannelStart, NoteAge, SynthLayer, SYNTH_POOL_VOICES};

/// The last note of a channel.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChannelOwner {
    layer: usize,
    slot: usize,
    born: NoteAge,
}

/// The channels, never used ones first.
pub(super) type Channels = [Option<ChannelOwner>; SYNTH_POOL_VOICES];

pub(super) const NO_CHANNELS: Channels = [None; SYNTH_POOL_VOICES];

/// The channel of the next note. VERIFIED (run, ARM harness): a never used voice is taken before
/// a released one, lowest number first; then the oldest released, else the oldest held
/// (`synth-voice-pool.md`). Allocation free.
/// Check of the port: `channels_go_never_used_first_then_oldest_released`.
fn next_channel(channels: &Channels, layers: [&SynthLayer; 3]) -> usize {
    if let Some(free) = channels.iter().position(Option::is_none) {
        return free;
    }
    let rank = |owner: &ChannelOwner| {
        let layer = layers[owner.layer];
        let mine = layer.note_of(owner.slot) == owner.born;
        (mine && layer.holds(owner.slot), owner.born)
    };
    let oldest = channels
        .iter()
        .enumerate()
        .filter_map(|(c, o)| o.map(|o| (rank(&o), c)))
        .min();
    oldest.map_or(0, |(_, c)| c)
}

impl Stage4Engine {
    /// Note-on of synth layer `index` (0 to 2), on the shared channel when the layer takes one.
    pub(super) fn synth_note_on(&mut self, index: usize, note: u8, velocity: u8, gain: f32) {
        let layers: [&SynthLayer; 3] = [&self.synth_a, &self.synth_b, &self.synth_c];
        let start = layers[index].takes_channels().then(|| {
            let channel = next_channel(&self.synth_channels, layers);
            let carried = self.synth_channels[channel].and_then(|o| {
                let layer = layers[o.layer];
                (layer.note_of(o.slot) == o.born).then(|| layer.carried(o.slot))
            });
            ChannelStart { channel, carried }
        });
        let layer = match index {
            0 => &mut self.synth_a,
            1 => &mut self.synth_b,
            _ => &mut self.synth_c,
        };
        layer.next_channel = start;
        layer.channel_slot = None;
        layer.note_on_with_gain(note, velocity, gain);
        layer.next_channel = None;
        if let (Some(start), Some(slot)) = (start, layer.channel_slot.take()) {
            let born = layer.note_of(slot);
            self.synth_channels[start.channel] = Some(ChannelOwner {
                layer: index,
                slot,
                born,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_go_never_used_first_then_oldest_released() {
        let engine = Stage4Engine::new(48_000.0);
        let layers: [&SynthLayer; 3] = [&engine.synth_a, &engine.synth_b, &engine.synth_c];
        let mut channels = NO_CHANNELS;
        assert_eq!(next_channel(&channels, layers), 0);
        channels[0] = Some(ChannelOwner {
            layer: 0,
            slot: 0,
            born: (5, 0),
        });
        assert_eq!(next_channel(&channels, layers), 1);
        for (c, slot) in channels.iter_mut().enumerate() {
            *slot = Some(ChannelOwner {
                layer: 0,
                slot: 0,
                born: (100 - c as u64, 0),
            });
        }
        // no voice of these owners sounds, so the oldest note goes
        assert_eq!(next_channel(&channels, layers), SYNTH_POOL_VOICES - 1);
    }

    /// Three poly Analog layers with the image's made-up channel words.
    fn engine(channels: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        let words = std::sync::Arc::new(crate::synth::made_up_start_phases());
        for layer in [&mut e.synth_a, &mut e.synth_b, &mut e.synth_c] {
            layer.osc_mode = crate::synth::SynthOscMode::Analog;
            layer.voice_channels = channels;
            layer.stage_unison_phases = Some(words.clone());
        }
        e
    }

    fn key(e: &mut Stage4Engine, note: u8) {
        for id in [LayerId::SynthA, LayerId::SynthB, LayerId::SynthC] {
            e.layer_note_on(id, note, 100, NoteRoute::Global, 1.0);
        }
    }

    fn channels_taken(e: &Stage4Engine) -> Vec<usize> {
        let owners = e.synth_channels.iter().enumerate();
        owners.filter_map(|(c, o)| o.map(|_| c)).collect()
    }

    fn start_phases(e: &Stage4Engine) -> [f32; 3] {
        [&e.synth_a, &e.synth_b, &e.synth_c].map(|l| l.start_phase(0))
    }

    #[test]
    fn layers_of_one_key_start_on_their_own_channels() {
        let mut off = engine(false);
        key(&mut off, 60);
        assert_eq!(start_phases(&off), [0.0; 3]);
        assert!(channels_taken(&off).is_empty());

        let mut on = engine(true);
        key(&mut on, 60);
        // made-up words: channel `c` is `c` times 1/16
        assert_eq!(start_phases(&on), [0.0, 0.0625, 0.125]);
        assert_eq!(channels_taken(&on), [0, 1, 2]);
        key(&mut on, 64);
        assert_eq!(channels_taken(&on), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_mono_layer_takes_no_shared_channel() {
        let mut e = engine(true);
        e.synth_a.mono = true;
        key(&mut e, 60);
        assert_eq!(channels_taken(&e), [0, 1]);
        assert_eq!(start_phases(&e), [0.0, 0.0, 0.0625]);
    }
}
