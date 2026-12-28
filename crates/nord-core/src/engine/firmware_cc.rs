//! MIDI controllers the firmware acts on and the v1.6X manual does not describe (or describes with
//! other numbers). Spec: `docs/specs/midi-and-control.md` section 3.2; evidence:
//! `docs/research/undocumented-midi-cc.md`; decision: D1836 (`--legacy-midi-cc` turns it off).
//!
//! VERIFIED (controller to parameter and value law): the ARM harness run of
//! `tools/arm_midi_cc_laws.py` on OS v1.66, checked by the test
//! `the_value_laws_are_the_measured_firmware_laws`.
//! ASSUMED: the firmware writes a synth controller to the focused layer only. The engine has no
//! focus state, so every Synth layer takes it, as `CC59` / `CC60` do. The same for the FX-focused
//! amp of `CC106`.

use super::Stage4Engine;
use crate::synth_params::vibrato_cents_from_amount;

/// CC10: stereo balance of every output pair (no manual entry).
const PAN: u8 = 10;
/// CC45: Synth vibrato rate (the manual prints it as the amount).
const VIBRATO_RATE: u8 = 45;
/// CC46: Synth vibrato amount (the manual prints it as the rate).
const VIBRATO_AMOUNT: u8 = 46;
/// CC58: Synth Osc Envelope amount (no manual entry).
const OSC_ENV_AMOUNT: u8 = 58;
/// CC78: Synth KB Hold (no manual entry).
const KB_HOLD: u8 = 78;
/// CC106: Amp drive (the manual prints `101`, which the firmware ignores).
const AMP_DRIVE: u8 = 106;
/// CC111: Rotary speaker on / off (no manual entry).
const ROTARY_ON: u8 = 111;

/// Balance centre: both sides at unity.
pub(super) const PAN_CENTRE: u8 = 64;

/// The firmware's knob law: `min + (value * (max - min + 1)) >> 7`.
///
/// VERIFIED: all 128 values of CC45 (`0..=127`), CC46 (`0..=50`) and CC58 (`-60..=60`) read back
/// from the ARM value cells, and the `>= 64` switch of CC78 / CC111, `tools/arm_midi_cc_laws.py`.
pub(super) fn knob(value: u8, min: i32, max: i32) -> i32 {
    min + ((i32::from(value.min(127)) * (max - min + 1)) >> 7)
}

/// CC10 balance as `[left, right]` gains.
///
/// VERIFIED: the 14 FX core output gain words the ARM writes follow `min(127 - v, 63) / 63` (left)
/// and `min(v, 64) / 64` (right) of their centre value for every `v`, to float rounding
/// (`tools/arm_midi_cc_laws.py pan`), checked by the test `the_balance_law_is_linear_around_64`.
pub(super) fn balance(value: u8) -> [f32; 2] {
    let v = value.min(127);
    [
        f32::from((127 - v).min(63)) / 63.0,
        f32::from(v.min(64)) / 64.0,
    ]
}

impl Stage4Engine {
    /// Acts on one of the controllers above, already filtered by channel and MIDI menu.
    pub(super) fn firmware_cc(&mut self, controller: u8, value: u8) {
        if !self.firmware_midi_cc {
            return;
        }
        match controller {
            PAN => self.midi_pan = value.min(127),
            VIBRATO_RATE => {
                // the program decoder's scale of the same 0..127 field
                let hz = 2.0 + 6.0 * knob(value, 0, 127) as f32 / 127.0;
                for synth in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
                    synth.vibrato_rate_hz = hz;
                }
            }
            VIBRATO_AMOUNT => {
                // the program decoder's scale of the same 0..50 field
                let cents = vibrato_cents_from_amount(knob(value, 0, 50) as f32 / 5.0);
                for synth in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
                    synth.vibrato_depth_cents = cents;
                }
            }
            OSC_ENV_AMOUNT => {
                let amount = knob(value, -60, 60) as f32 / 60.0;
                for m in &mut self.synth_morph {
                    m.osc_env_amount.base = (amount + 1.0) * 0.5;
                }
                for synth in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
                    synth.osc_env_amount = amount;
                }
            }
            KB_HOLD => {
                // switching off releases the latched notes on the next frame (`update_hold`)
                let on = knob(value, 0, 1) == 1;
                for synth in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
                    synth.perf.kb_hold = on;
                }
            }
            AMP_DRIVE => {
                // ASSUMED scale: the panel range 0..127, the program decoder's 0..10
                let drive = f32::from(value.min(127)) / 127.0;
                for chain in self.fx_chains.iter_mut() {
                    chain.morph.amp_drive.base = drive;
                    chain.drive_amount = drive;
                }
            }
            ROTARY_ON => {
                let on = knob(value, 0, 1) == 1;
                self.organ_a.rotary_enabled = on;
                self.organ_b.rotary_enabled = on;
            }
            _ => {}
        }
    }

    /// The balance gains of the next frame, smoothed like the master volume.
    ///
    /// ASSUMED: the smoothing (the CC7 gate pole) on the balance words.
    #[inline]
    pub(super) fn next_pan_gains(&mut self) -> [f32; 2] {
        let [left, right] = balance(self.midi_pan);
        [
            self.pan_smoother[0].next(left),
            self.pan_smoother[1].next(right),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::LayerId;
    use crate::midi::MidiEvent;

    fn cc(e: &mut Stage4Engine, controller: u8, value: u8) {
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller,
            value,
        });
    }

    #[test]
    fn the_value_laws_are_the_measured_firmware_laws() {
        // samples of the ARM run
        assert_eq!(
            [0, 2, 3, 63, 64, 127].map(|v| knob(v, -60, 60)),
            [-60, -59, -58, -1, 0, 60]
        );
        assert_eq!(
            [2, 3, 37, 63, 93, 127].map(|v| knob(v, 0, 50)),
            [0, 1, 14, 25, 37, 50]
        );
        assert!((0..128).all(|v| knob(v, 0, 127) == i32::from(v)));
        assert_eq!([0, 63, 64, 127].map(|v| knob(v, 0, 1)), [0, 0, 1, 1]);
    }

    #[test]
    fn the_balance_law_is_linear_around_64() {
        assert_eq!(balance(64), [1.0, 1.0]);
        assert_eq!(balance(0), [1.0, 0.0]);
        assert_eq!(balance(127), [0.0, 1.0]);
        assert_eq!(balance(32), [1.0, 0.5]);
        assert_eq!(balance(96), [31.0 / 63.0, 1.0]);
    }

    #[test]
    fn cc10_silences_one_side_of_both_output_pairs_and_centre_is_exact() {
        let render = |pan: Option<u8>| {
            let mut e = Stage4Engine::new(48_000.0);
            e.scene.scene_1_mask = 1 << LayerId::PianoA as u8;
            if let Some(v) = pan {
                cc(&mut e, PAN, v);
            }
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            });
            (0..512).map(|_| e.render_frame()).collect::<Vec<_>>()
        };
        let plain = render(None);
        assert!(plain.iter().any(|f| f[1] != 0.0));
        assert_eq!(render(Some(64)), plain, "the centre changes nothing");
        assert!(render(Some(0)).iter().all(|f| f[1] == 0.0));
        assert!(render(Some(127)).iter().all(|f| f[0] == 0.0));
    }

    #[test]
    fn synth_controllers_reach_every_synth_layer() {
        let mut e = Stage4Engine::new(48_000.0);
        cc(&mut e, VIBRATO_RATE, 127);
        cc(&mut e, VIBRATO_AMOUNT, 127);
        cc(&mut e, OSC_ENV_AMOUNT, 0);
        cc(&mut e, KB_HOLD, 127);
        for s in [&e.synth_a, &e.synth_b, &e.synth_c] {
            assert_eq!(s.vibrato_rate_hz, 8.0);
            assert_eq!(s.vibrato_depth_cents, vibrato_cents_from_amount(10.0));
            assert_eq!(s.osc_env_amount, -1.0);
            assert!(s.perf.kb_hold);
        }
        assert!(e.synth_morph.iter().all(|m| m.osc_env_amount.base == 0.0));
        cc(&mut e, KB_HOLD, 63);
        assert!(!e.synth_a.perf.kb_hold);
    }

    #[test]
    fn cc78_off_releases_the_latched_notes() {
        let mut e = Stage4Engine::new(48_000.0);
        e.scene.scene_1_mask = 1 << LayerId::SynthA as u8;
        cc(&mut e, KB_HOLD, 127);
        for (velocity, on) in [(100, true), (0, false)] {
            e.handle_midi(if on {
                MidiEvent::NoteOn {
                    channel: 0,
                    note: 60,
                    velocity,
                }
            } else {
                MidiEvent::NoteOff {
                    channel: 0,
                    note: 60,
                    velocity,
                }
            });
            e.render_frame();
        }
        assert_eq!(e.synth_a.gated_voices(), 1);
        cc(&mut e, KB_HOLD, 0);
        e.render_frame();
        assert_eq!(e.synth_a.gated_voices(), 0);
    }

    #[test]
    fn drive_and_rotary_follow_their_controllers() {
        let mut e = Stage4Engine::new(48_000.0);
        cc(&mut e, AMP_DRIVE, 127);
        assert!(e.fx_chains.iter().all(|c| c.drive_amount == 1.0));
        cc(&mut e, ROTARY_ON, 127);
        assert!(e.organ_a.rotary_enabled && e.organ_b.rotary_enabled);
        cc(&mut e, ROTARY_ON, 0);
        assert!(!e.organ_a.rotary_enabled && !e.organ_b.rotary_enabled);
    }

    #[test]
    fn the_opt_out_ignores_them_all() {
        let mut e = Stage4Engine::new(48_000.0);
        e.firmware_midi_cc = false;
        let (rate, rotary) = (e.synth_a.vibrato_rate_hz, e.organ_a.rotary_enabled);
        cc(&mut e, PAN, 0);
        cc(&mut e, VIBRATO_RATE, 127);
        cc(&mut e, KB_HOLD, 127);
        cc(&mut e, ROTARY_ON, u8::from(!rotary) * 127);
        assert_eq!(e.midi_pan, PAN_CENTRE);
        assert_eq!(e.synth_a.vibrato_rate_hz, rate);
        assert!(!e.synth_a.perf.kb_hold);
        assert_eq!(e.organ_a.rotary_enabled, rotary);
    }
}
