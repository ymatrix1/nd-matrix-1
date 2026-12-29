//! Layer SOLO monitor (manual p.15 and p.42): only the chosen layer is heard.
//!
//! It acts on the mix, not on the layer switches: the muted layers keep playing and the program
//! (layer ON flags of both scenes, STORE) is untouched. Spec:
//! `docs/specs/visual-style-and-panel.md`.

use super::Stage4Engine;
use crate::morph::LayerId;

/// ASSUMED: 5 ms fade when a layer joins or leaves the mix, the same length as the rack power
/// ramp of the engine; the hardware's switching time was not measured.
const FADE_SECONDS: f32 = 0.005;

/// The monitored layer and the mix gain of each of the seven layers.
#[derive(Debug, Clone, Copy)]
pub(super) struct LayerMonitor {
    layer: Option<LayerId>,
    gains: [f32; 7],
    step: f32,
}

impl LayerMonitor {
    pub(super) fn new(sample_rate: f32) -> Self {
        Self {
            layer: None,
            gains: [1.0; 7],
            step: 1.0 / (FADE_SECONDS * sample_rate).max(1.0),
        }
    }

    /// The gain of layer `i` for the next frame; exactly `1.0` while nothing was ever monitored.
    #[inline]
    pub(super) fn next(&mut self, i: usize) -> f32 {
        let target = match self.layer {
            Some(layer) if layer as usize != i => 0.0,
            _ => 1.0,
        };
        let gain = &mut self.gains[i];
        *gain = if *gain < target {
            (*gain + self.step).min(target)
        } else {
            (*gain - self.step).max(target)
        };
        *gain
    }
}

impl Stage4Engine {
    /// Monitors `layer` alone (SOLO), or every layer again with `None`. Real-time safe.
    pub fn set_layer_monitor(&mut self, layer: Option<LayerId>) {
        self.layer_monitor.layer = layer;
    }

    /// The layer SOLO monitors, if any.
    pub fn layer_monitor(&self) -> Option<LayerId> {
        self.layer_monitor.layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::MidiEvent;

    /// Peak of the next `frames` frames.
    fn peak(e: &mut Stage4Engine, frames: usize) -> f32 {
        (0..frames).fold(0.0, |top, _| {
            let [l, r] = e.render_frame();
            top.max(l.abs()).max(r.abs())
        })
    }

    fn organ_note() -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.scene.scene_1_mask = 1 << LayerId::OrganA as u8;
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        e
    }

    #[test]
    fn another_monitored_layer_mutes_and_leaving_solo_brings_the_note_back() {
        let mut e = organ_note();
        let heard = peak(&mut e, 4_800);
        assert!(heard > 0.01);
        e.set_layer_monitor(Some(LayerId::PianoB));
        peak(&mut e, 48_000);
        assert!(peak(&mut e, 4_800) < 1.0e-4, "only Piano B is heard");
        assert_eq!(e.scene.scene_1_mask, 1, "the layer switches are untouched");
        e.set_layer_monitor(None);
        assert_eq!(e.layer_monitor(), None);
        assert!(
            peak(&mut e, 4_800) > 0.5 * heard,
            "the note was held all along"
        );
    }

    #[test]
    fn the_monitored_layer_plays_bit_identically() {
        let (mut plain, mut solo) = (organ_note(), organ_note());
        solo.set_layer_monitor(Some(LayerId::OrganA));
        for _ in 0..4_800 {
            assert_eq!(plain.render_frame(), solo.render_frame());
        }
    }

    #[test]
    fn the_gain_ramps_and_stays_one_without_solo() {
        let mut m = LayerMonitor::new(1_000.0);
        assert_eq!(m.next(0), 1.0);
        m.layer = Some(LayerId::OrganB);
        let fade: Vec<f32> = (0..6).map(|_| m.next(0)).collect();
        assert!(fade[0] < 1.0 && fade[0] > 0.0, "{fade:?}");
        assert_eq!(fade[5], 0.0);
        assert_eq!(m.next(1), 1.0, "the monitored layer is untouched");
    }
}
