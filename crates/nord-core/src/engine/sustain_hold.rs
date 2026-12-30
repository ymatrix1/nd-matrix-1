//! How long the organ and synth layers hold a released key, including the opt-in firmware rules
//! (`Stage4Engine::firmware_sustain_hold`, `--firmware-sustain-hold`): the half pedal holds, the
//! sostenuto pedal holds, and sostenuto pressed on a fully pressed sustain pedal latches it.
//!
//! EMPIRICAL for synth and organ layers: ARM runs of OS v1.66 (`tools/arm_synth_sustain.py`,
//! `docs/research/synth-sustped.md` s5 and s6). The firmware holds on the ARM and sends the key-off word at pedal up. Pianos hold
//! by their own rules; Extern layers forward the pedal.

use super::pedal_assign::TripleFunc;
use super::{LayerId, Stage4Engine};

/// The layers whose release the engine defers.
const HELD_LAYERS: [LayerId; 5] = [
    LayerId::OrganA,
    LayerId::OrganB,
    LayerId::SynthA,
    LayerId::SynthB,
    LayerId::SynthC,
];

fn bit(note: u8) -> u128 {
    1u128 << note.min(127)
}

/// A pedal input that can be assigned Sostenuto.
#[derive(Clone, Copy)]
pub(super) enum SostInput {
    /// Triple Pedal `2 * unit + pedal` (0..4).
    Triple(u8),
    FootSwitch,
    FootSwitchB,
}

impl SostInput {
    fn mask(self) -> u8 {
        1 << match self {
            SostInput::Triple(i) => i.min(3),
            SostInput::FootSwitch => 4,
            SostInput::FootSwitchB => 5,
        }
    }
}

impl Stage4Engine {
    /// Whether the pedals defer every key release of an organ or synth `layer`.
    pub(super) fn sustain_holds(&self, layer: LayerId) -> bool {
        self.sustain_is_full(layer)
            || (self.firmware_sustain_hold
                && (self.layer_sustain_half_cc(layer) || self.pedals.sost_latch[layer as usize]))
    }

    /// Whether the release of `note` on `layer` is deferred.
    pub(super) fn holds_release(&self, layer: LayerId, note: u8) -> bool {
        self.sustain_holds(layer) || self.pedals.sost_captured[layer as usize] & bit(note) != 0
    }

    /// Releases what the pedals of `layer` deferred, once nothing holds it any more.
    /// `was_full`: the pedal, or the sostenuto latch on it, was fully down until now, which a Synth layer under the firmware
    /// rules releases differently (`SynthLayer::release_full_pedal`). SUSTPED switched off on a
    /// full pedal counts as that lift (EMPIRICAL, ARM run, `synth-sustped.md` s6).
    pub(super) fn release_lifted(&mut self, layer: LayerId, was_full: bool) {
        let synth = match layer {
            _ if !(was_full && self.firmware_sustain_hold) => return self.release_held(layer),
            LayerId::SynthA | LayerId::SynthB | LayerId::SynthC => layer,
            _ => return self.release_held(layer),
        };
        let mask = self.take_held(synth);
        match synth {
            LayerId::SynthA => self.synth_a.release_full_pedal(mask),
            LayerId::SynthB => self.synth_b.release_full_pedal(mask),
            _ => self.synth_c.release_full_pedal(mask),
        }
    }

    /// A press (`down`) or release edge of the sostenuto pedal for the organ and synth layers.
    /// SUSTPED gates it, as it gates sustain.
    ///
    /// VERIFIED (OS v1.66, `tools/verify_telemetry_sustain.py`; ARM run `tools/arm_synth_sustain.py`,
    /// `synth-sustped.md` s5): KeyMgr `0xC00C73EC` guards sostenuto (`0x22`) with one flag at
    /// `+0xA48`: the press branch (`0xC00C75F8`) returns when it is 1, scans 128 note slots
    /// (`+0x3C..=+0x238`), latches `+0xA4C` when sustain `+0x840 > 1`, and sets `+0xA48 = 1`; the
    /// release branch (`0xC00C7430`) returns when it is 0 and clears `+0xA48 = 0` at `0xC00C7570`.
    /// So a second press before a release captures nothing, and one release ends the hold.
    /// ASSUMED: two pedals assigned Sostenuto reach the firmware as these same presses and releases
    /// (no pedal board harness).
    pub(super) fn set_sostenuto_hold(&mut self, down: bool) {
        self.clock_sostenuto(down);
        for layer in HELD_LAYERS {
            let idx = layer as usize;
            if down {
                if !self.firmware_sustain_hold
                    || !self.pedals.sustped[idx]
                    || self.extern_index(layer).is_some()
                    || self.pedals.sost_engaged[idx]
                {
                    continue;
                }
                self.pedals.sost_engaged[idx] = true;
                self.pedals.sost_captured[idx] = self.pedals.held[idx] | self.keys_down(layer);
                self.pedals.sost_latch[idx] = self.sustain_is_full(layer);
            } else {
                self.pedals.sost_engaged[idx] = false;
                self.pedals.sost_captured[idx] = 0;
                // A latched hold is a full pedal's: releasing it is that pedal's lift.
                let latched = std::mem::replace(&mut self.pedals.sost_latch[idx], false);
                if !self.sustain_holds(layer) {
                    self.release_lifted(layer, latched);
                }
            }
        }
    }

    /// Forgets the sostenuto capture and latch and releases the deferred notes (PANIC).
    pub(super) fn clear_pedal_holds(&mut self) {
        self.clear_clock_hold();
        self.pedals.sost_captured = [0; 7];
        self.pedals.sost_latch = [false; 7];
        self.pedals.sost_engaged = [false; 7];
        for layer in HELD_LAYERS {
            self.release_held(layer);
        }
    }

    /// Call after a pedal edge ran `func` (`None`: the input has no pedal function now). A release
    /// of an input whose press was Sostenuto ends that hold even if it was reassigned meanwhile.
    pub(super) fn finish_sostenuto_edge(
        &mut self,
        input: SostInput,
        func: Option<TripleFunc>,
        pressed: bool,
        released: bool,
    ) {
        let mask = input.mask();
        if pressed && func == Some(TripleFunc::Sostenuto) {
            self.pedals.sost_inputs |= mask;
        }
        if released && self.pedals.sost_inputs & mask != 0 {
            self.pedals.sost_inputs &= !mask;
            if func != Some(TripleFunc::Sostenuto) {
                self.apply_pedal_func(TripleFunc::Sostenuto, 0, false, true);
            }
        }
    }

    /// Forgets every sostenuto capture and latch (the firmware hold switched off).
    pub(crate) fn drop_sostenuto_holds(&mut self) {
        self.pedals.sost_captured = [0; 7];
        self.pedals.sost_latch = [false; 7];
    }

    /// SUSTPED off takes the pedals off a layer: its sostenuto capture and latch go with it.
    /// Returns whether a latch was dropped, which releases like a full pedal's lift, also after
    /// the pedal itself is up.
    ///
    /// EMPIRICAL (ARM run, `synth-sustped.md` s6): Mono priority Off releases without returning.
    pub(super) fn drop_sostenuto_without_sustped(&mut self, layer: LayerId) -> bool {
        let idx = layer as usize;
        if self.pedals.sustped[idx] {
            return false;
        }
        self.pedals.sost_captured[idx] = 0;
        std::mem::replace(&mut self.pedals.sost_latch[idx], false)
    }

    /// Sounding notes of `layer` whose key is physically down on any channel.
    fn keys_down(&self, layer: LayerId) -> u128 {
        let mut mask = 0;
        for channel in 0..16 {
            for note in 0..128u8 {
                if self.note_hold_counts[channel][usize::from(note)][layer as usize] > 0 {
                    mask |= bit(self.sounding_note(channel, note));
                }
            }
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::PedalSource;
    use crate::midi::MidiEvent;

    const LAYER: LayerId = LayerId::SynthA;

    fn engine(on: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.layer_init(crate::engine::LayerInitTarget::SynthA);
        e.pedals.sustped[LAYER as usize] = true;
        e.firmware_sustain_hold = on;
        e
    }

    fn key(e: &mut Stage4Engine, note: u8, down: bool) {
        let (channel, velocity) = (0, if down { 90 } else { 0 });
        e.handle_midi(if down {
            MidiEvent::NoteOn {
                channel,
                note,
                velocity,
            }
        } else {
            MidiEvent::NoteOff {
                channel,
                note,
                velocity,
            }
        });
    }

    fn pedal(e: &mut Stage4Engine, controller: u8, value: u8) {
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller,
            value,
        });
    }

    fn gated(e: &Stage4Engine, note: u8) -> bool {
        e.synth_a
            .active_voices()
            .any(|(_, n, gate, _)| gate && n == note)
    }

    #[test]
    fn half_pedal_holds_only_with_the_switch() {
        for on in [false, true] {
            let mut e = engine(on);
            key(&mut e, 60, true);
            pedal(&mut e, 64, 64);
            key(&mut e, 60, false);
            assert_eq!(gated(&e, 60), on, "switch {on}");
            pedal(&mut e, 64, 0);
            assert!(!gated(&e, 60), "pedal up releases, switch {on}");
        }
    }

    #[test]
    fn full_then_half_keeps_the_note_and_a_late_half_does_not_catch_it() {
        let mut e = engine(true);
        key(&mut e, 60, true);
        pedal(&mut e, 64, 127);
        key(&mut e, 60, false);
        pedal(&mut e, 64, 64);
        assert!(gated(&e, 60));
        pedal(&mut e, 64, 0);
        assert!(!gated(&e, 60));
        key(&mut e, 62, true);
        key(&mut e, 62, false);
        pedal(&mut e, 64, 64);
        assert!(!gated(&e, 62));
    }

    #[test]
    fn sostenuto_holds_the_keys_down_at_the_press_and_no_later_ones() {
        for on in [false, true] {
            let mut e = engine(on);
            key(&mut e, 60, true);
            pedal(&mut e, 66, 127);
            key(&mut e, 64, true);
            key(&mut e, 60, false);
            key(&mut e, 64, false);
            assert_eq!(gated(&e, 60), on, "switch {on}");
            assert!(!gated(&e, 64), "struck after the press, switch {on}");
            // a re-struck captured key stays held
            key(&mut e, 60, true);
            key(&mut e, 60, false);
            assert_eq!(gated(&e, 60), on);
            pedal(&mut e, 66, 0);
            assert!(!gated(&e, 60));
        }
    }

    #[test]
    fn sostenuto_captures_a_sustain_held_note_and_keeps_it_after_sustain_lifts() {
        let mut e = engine(true);
        key(&mut e, 60, true);
        pedal(&mut e, 64, 64);
        key(&mut e, 60, false);
        pedal(&mut e, 66, 127);
        pedal(&mut e, 64, 0);
        assert!(gated(&e, 60));
        // pressed on the half pedal: no latch, a new note releases at once
        key(&mut e, 62, true);
        key(&mut e, 62, false);
        assert!(!gated(&e, 62));
        pedal(&mut e, 66, 0);
        assert!(!gated(&e, 60));
    }

    #[test]
    fn sostenuto_on_a_full_sustain_pedal_latches_it() {
        let mut e = engine(true);
        pedal(&mut e, 64, 127);
        pedal(&mut e, 66, 127);
        pedal(&mut e, 64, 0);
        key(&mut e, 62, true);
        key(&mut e, 62, false);
        assert!(gated(&e, 62), "latched level holds new notes");
        pedal(&mut e, 66, 0);
        assert!(!gated(&e, 62));
    }

    #[test]
    fn sostenuto_lift_leaves_notes_to_a_pressed_sustain_pedal() {
        let mut e = engine(true);
        key(&mut e, 60, true);
        pedal(&mut e, 66, 127);
        pedal(&mut e, 64, 127);
        key(&mut e, 60, false);
        pedal(&mut e, 66, 0);
        assert!(gated(&e, 60));
        pedal(&mut e, 64, 0);
        assert!(!gated(&e, 60));
    }

    #[test]
    fn a_second_sostenuto_press_captures_nothing_and_one_release_ends_the_hold() {
        use crate::engine::{TripleFunc, TriplePedal, TripleUnit};
        let mut e = engine(true);
        for pedal in [TriplePedal::Left, TriplePedal::Middle] {
            e.pedals
                .triple
                .set_func(TripleUnit::Tp2, pedal, TripleFunc::Sostenuto);
        }
        key(&mut e, 60, true);
        e.triple_pedal(TripleUnit::Tp2, TriplePedal::Left, 127);
        key(&mut e, 60, false);
        key(&mut e, 64, true);
        e.triple_pedal(TripleUnit::Tp2, TriplePedal::Middle, 127);
        key(&mut e, 64, false);
        assert!(gated(&e, 60));
        assert!(!gated(&e, 64), "struck after the first press");
        e.triple_pedal(TripleUnit::Tp2, TriplePedal::Middle, 0);
        assert!(!gated(&e, 60), "the Left pedal is still down");
        // after that release a new press captures again
        key(&mut e, 62, true);
        e.triple_pedal(TripleUnit::Tp2, TriplePedal::Middle, 127);
        key(&mut e, 62, false);
        assert!(gated(&e, 62));
    }

    #[test]
    fn sustped_gates_sostenuto_and_panic_forgets_the_capture() {
        let mut e = engine(true);
        e.pedals.sustped[LAYER as usize] = false;
        key(&mut e, 60, true);
        pedal(&mut e, 66, 127);
        key(&mut e, 60, false);
        assert!(!gated(&e, 60));
        e.pedals.sustped[LAYER as usize] = true;
        key(&mut e, 62, true);
        pedal(&mut e, 66, 0);
        pedal(&mut e, 66, 127);
        e.panic();
        assert_eq!(e.pedals.sost_captured, [0; 7]);
        e.set_sustain_cc(PedalSource::Global, 0);
        key(&mut e, 62, true);
        key(&mut e, 62, false);
        assert!(!gated(&e, 62));
    }

    #[test]
    fn panic_releases_the_deferred_notes_on_synth_and_organ_layers() {
        for on in [false, true] {
            let mut e = engine(on);
            e.pedals.sustped[LayerId::OrganA as usize] = true;
            key(&mut e, 60, true);
            pedal(&mut e, 64, 127);
            key(&mut e, 60, false);
            assert!(gated(&e, 60));
            e.pedals.held[LayerId::OrganA as usize] |= bit(61);
            e.panic();
            assert!(!gated(&e, 60), "PANIC releases, switch {on}");
            assert_eq!(e.pedals.held, [0; 7]);
            pedal(&mut e, 64, 0);
            assert!(!gated(&e, 60));
        }
    }

    #[test]
    fn panic_releases_a_note_the_sostenuto_pedal_holds() {
        let mut e = engine(true);
        key(&mut e, 60, true);
        pedal(&mut e, 66, 127);
        key(&mut e, 60, false);
        assert!(gated(&e, 60));
        e.panic();
        assert!(!gated(&e, 60));
    }

    #[test]
    fn dropping_a_latch_after_the_pedal_is_up_releases_like_a_full_lift() {
        let mut e = engine(true);
        e.synth_a.mono = true;
        key(&mut e, 67, true);
        key(&mut e, 60, true);
        pedal(&mut e, 64, 127);
        pedal(&mut e, 66, 127);
        pedal(&mut e, 64, 0);
        key(&mut e, 60, false);
        assert!(gated(&e, 60), "the latch holds it");
        e.pedals.sustped[LAYER as usize] = false;
        e.refresh_pedal_routing();
        assert!(
            !gated(&e, 60) && !gated(&e, 67),
            "no return to the held key"
        );
    }

    #[test]
    fn turning_sustped_off_drops_the_sostenuto_latch_and_capture() {
        let mut e = engine(true);
        key(&mut e, 60, true);
        pedal(&mut e, 64, 127);
        pedal(&mut e, 66, 127);
        pedal(&mut e, 64, 0);
        key(&mut e, 60, false);
        assert!(gated(&e, 60));
        e.pedals.sustped[LAYER as usize] = false;
        e.refresh_pedal_routing();
        assert!(!gated(&e, 60), "the deferred note releases");
        key(&mut e, 62, true);
        key(&mut e, 62, false);
        assert!(!gated(&e, 62), "no latch left");
    }

    #[test]
    fn panic_releases_a_deferred_note_under_kb_hold() {
        let mut e = engine(false);
        e.synth_a.perf.kb_hold = true;
        key(&mut e, 60, true);
        pedal(&mut e, 64, 127);
        key(&mut e, 60, false);
        assert!(gated(&e, 60));
        e.panic();
        assert!(!gated(&e, 60), "the pedal release must not latch again");
    }

    #[test]
    fn switching_the_firmware_hold_off_drops_the_sostenuto_capture() {
        let mut e = engine(true);
        key(&mut e, 60, true);
        pedal(&mut e, 66, 127);
        key(&mut e, 60, false);
        assert!(gated(&e, 60));
        crate::render_opts_pedal_hold::apply_pedal_hold(&mut e, false, false, false);
        assert!(!gated(&e, 60), "no capture survives the switch");
    }

    #[test]
    fn a_reassigned_pedal_still_releases_its_sostenuto_hold() {
        use crate::engine::pedal_assign::{TripleFunc, TriplePedal, TripleUnit};
        use crate::engine::pedals::FootSwitchFunc;
        let mut e = engine(true);
        key(&mut e, 60, true);
        pedal(&mut e, 66, 127);
        key(&mut e, 60, false);
        e.pedals
            .triple
            .set_func(TripleUnit::Tp2, TriplePedal::Middle, TripleFunc::Pump);
        pedal(&mut e, 66, 0);
        assert!(!gated(&e, 60), "triple pedal");

        e.pedals.foot_switch = FootSwitchFunc::Triple(TripleFunc::Sostenuto);
        key(&mut e, 62, true);
        e.foot_switch(true);
        key(&mut e, 62, false);
        assert!(gated(&e, 62));
        e.pedals.foot_switch = FootSwitchFunc::Off;
        e.foot_switch(false);
        assert!(!gated(&e, 62), "foot switch");

        e.pedals.foot_switch_b.func = TripleFunc::Sostenuto;
        key(&mut e, 64, true);
        e.foot_switch_b(true);
        key(&mut e, 64, false);
        assert!(gated(&e, 64));
        e.pedals.foot_switch_b.func = TripleFunc::Pump;
        e.foot_switch_b(false);
        assert!(!gated(&e, 64), "foot switch B");
    }
}
