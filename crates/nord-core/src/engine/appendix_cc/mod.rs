//! Controllers of manual Appendix II (p.68-70) received on top of `midi_dispatch.rs`: octave
//! shifts, Synth pans, glide, oscillator, envelopes, LFO rate and amount, the arpeggiator, and the
//! effect controllers of `effects.rs`. The same switch receives poly key pressure (D2004).
//! Spec: `docs/specs/midi-and-control.md` section 3.3; opt-in (`--firmware-appendix-cc`, D1877).
//!
//! VERIFIED (which parameter each number writes): the ARM run of `tools/arm_midi_cc.py` on OS
//! v1.66, `docs/research/data/midi-cc-firmware.csv`; ranges from
//! `docs/research/arm-edit-params.csv`. The value law is [`knob`] (VERIFIED for all 128 values of
//! every number here: `tools/arm_midi_cc_open.py laws`, `docs/research/data/midi-cc-laws.csv`,
//! checked by the test `every_number_here_has_a_measured_law`). A 7-bit value then reaches the
//! engine through the conversion a program load uses for the same stored field.
//! ASSUMED: the value acts on layer A of its section (the firmware's boot focus), as the NRPNs do
//! (`midi_nrpn.rs`); the engine has no MIDI focus. The pans name their layer.

mod effects;
mod envelope;
mod tune;
pub(super) use tune::TuneParts;

use super::firmware_cc::knob;
use super::*;
use crate::cbin::synth_arp::SynthArpDecoded;
use crate::cbin::LFO_RATE_HZ_TABLE;
use crate::synth::arp_rate::arp_bpm_from_raw;
use crate::synth::{clock_bin, ArpMode, ClockDivision};
use crate::synth_params::{set_osc_ctrl, GLIDE_MAX_SEC_PER_OCTAVE};
use crate::synth_params_arp::CLOCK_DIVISIONS;

const ORGAN_OCTAVE: u8 = 12;
const PIANO_OCTAVE: u8 = 35;
const SYNTH_PAN_C: u8 = 36;
const SYNTH_PAN_A: u8 = 40;
const SYNTH_PAN_B: u8 = 41;
const SYNTH_OCTAVE: u8 = 44;
const TUNE_FINE: u8 = 47;
const GLIDE: u8 = 48;
const FILTER_ATTACK: u8 = 49;
const FILTER_DECAY: u8 = 50;
const FILTER_RELEASE: u8 = 51;
const OSC_ATTACK: u8 = 52;
const OSC_DECAY: u8 = 53;
const LFO_AMOUNT: u8 = 54;
const TUNE_COARSE: u8 = 55;
const OSC_CTRL: u8 = 56;
const OSC_RELEASE: u8 = 57;
const AMP_ATTACK: u8 = 68;
const AMP_DECAY: u8 = 69;
const AMP_RELEASE: u8 = 71;
const FILTER_ENV_AMOUNT: u8 = 73;
const ARP_RATE: u8 = 74;
const ARP_RANGE: u8 = 76;
const ARP_RUN: u8 = 77;
const LFO_RATE: u8 = 79;

/// An octave shift of the firmware range `-6..=6`, held to what the engine layer plays.
fn octave(value: u8, reach: i32) -> i8 {
    knob(value, -6, 6).clamp(-reach, reach) as i8
}

impl Stage4Engine {
    /// Acts on one controller of this module, already filtered by channel and MIDI menu, and
    /// reports whether it was one. No allocation.
    pub(super) fn appendix_cc(&mut self, controller: u8, value: u8) -> bool {
        if !self.appendix_midi_cc {
            return false;
        }
        let v = value.min(127);
        let norm = f32::from(v) / 127.0;
        match controller {
            ORGAN_OCTAVE => self.organ_a.octave_shift = octave(v, 2),
            PIANO_OCTAVE => self.piano_a.octave_shift = octave(v, 2),
            SYNTH_OCTAVE => self.synth_a.octave_offset = octave(v, 3),
            // heard as the pan of a loaded program is (`--legacy-synth-layer-pan` turns both off)
            SYNTH_PAN_A => self.synth_a.layer_pan = knob(v, -60, 60) as i8,
            SYNTH_PAN_B => self.synth_b.layer_pan = knob(v, -60, 60) as i8,
            SYNTH_PAN_C => self.synth_c.layer_pan = knob(v, -60, 60) as i8,
            GLIDE => self.synth_a.glide_sec = norm * norm * GLIDE_MAX_SEC_PER_OCTAVE,
            OSC_CTRL => {
                let morph = &mut self.synth_morph[0];
                morph.osc_ctrl.base = norm;
                set_osc_ctrl(&mut self.synth_a, norm, morph.pulse_base);
            }
            TUNE_COARSE => self.tune_cc(Some(knob(v, -24, 24) as i16), None),
            TUNE_FINE => self.tune_cc(None, Some(knob(v, -50, 50) as i16)),
            OSC_ATTACK | OSC_DECAY | OSC_RELEASE | AMP_ATTACK | AMP_DECAY | AMP_RELEASE
            | FILTER_ATTACK | FILTER_DECAY | FILTER_RELEASE => self.envelope_cc(controller, v),
            FILTER_ENV_AMOUNT => {
                self.synth_morph[0].env_amount.base = norm;
                self.synth_a.filter_env_amount = norm;
            }
            LFO_AMOUNT => {
                self.synth_morph[0].lfo_amount.base = norm;
                self.synth_a.lfo_amount = norm;
            }
            LFO_RATE => {
                self.synth_morph[0].lfo_rate.base = norm;
                self.synth_a.lfo_rate_hz = LFO_RATE_HZ_TABLE[usize::from(v)];
                if let Some(bin) = &mut self.synth_a.lfo_clock_bin {
                    *bin = clock_bin(v);
                }
            }
            ARP_RATE => {
                self.synth_a.arp_rate_bpm = arp_bpm_from_raw(u32::from(v));
                let index = CLOCK_DIVISIONS * usize::from(v) / 128;
                self.synth_a.perf.arp_division = ClockDivision::from_index(index as i32);
            }
            ARP_RANGE => self.arp_range_cc(v),
            ARP_RUN => self.arp_run_cc(knob(v, 0, 1) == 1),
            effects::DELAY_MIX
            | effects::DELAY_RATE
            | effects::DELAY_FEEDBACK
            | effects::EQ_MID_FREQ
            | effects::ROTARY_DRIVE => self.effect_cc(controller, v),
            _ => return false,
        }
        true
    }

    /// The arpeggiator RANGE value: the envelope hardness in Gate mode, else the range.
    fn arp_range_cc(&mut self, v: u8) {
        let synth = &mut self.synth_a;
        if synth.arp_mode == ArpMode::Gate {
            let dec = SynthArpDecoded {
                range: v,
                ..Default::default()
            };
            synth.perf.gate_env = dec.gate_env();
            return;
        }
        self.synth_morph[0].arp_range.base = f32::from(v) / 127.0;
        let thirds = synth.range_thirds_of(v) as u8;
        synth.arp_range_raw = v;
        synth.arp_octave_range = 1 + thirds / 3;
        synth.perf.range_extra_thirds = thirds % 3;
    }

    /// RUN. ASSUMED: a stopped arpeggiator starts in the Arp mode of the stored direction; the
    /// engine's `ArpMode` does not keep Poly or Gate while stopped.
    fn arp_run_cc(&mut self, run: bool) {
        let synth = &mut self.synth_a;
        if !run {
            synth.arp_mode = ArpMode::Off;
        } else if synth.arp_mode == ArpMode::Off {
            synth.arp_mode = match synth.arp_direction {
                1 => ArpMode::Down,
                2 => ArpMode::UpDown,
                3 => ArpMode::Random,
                _ => ArpMode::Up,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn cc(e: &mut Stage4Engine, controller: u8, value: u8) {
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller,
            value,
        });
    }

    pub(super) fn engine() -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.appendix_midi_cc = true;
        e
    }

    #[test]
    fn the_value_law_spans_each_range() {
        assert_eq!([0, 64, 127].map(|v| knob(v, -60, 60)), [-60, 0, 60]);
        assert_eq!([0, 64, 127].map(|v| knob(v, -24, 24)), [-24, 0, 24]);
        assert_eq!([0, 63, 64, 127].map(|v| knob(v, 0, 1)), [0, 0, 1, 1]);
        assert!((0..128).all(|v| knob(v, 0, 127) == i32::from(v)));
    }

    #[test]
    fn poly_key_pressure_acts_as_channel_aftertouch() {
        let touch = |e: &mut Stage4Engine, channel, note| {
            e.handle_midi(MidiEvent::PolyAftertouch {
                channel,
                note,
                pressure: 127,
            });
            e.morph_controllers.aftertouch
        };
        let mut off = Stage4Engine::new(48_000.0);
        assert_eq!(touch(&mut off, 0, 60), 0.0, "opt-in");
        let mut e = engine();
        assert_eq!(touch(&mut e, 5, 60), 0.0, "Global channel only");
        assert_eq!(touch(&mut e, 0, 1), 1.0, "any key, sounding or not");
    }

    #[test]
    fn every_number_here_has_a_measured_law() {
        let table = include_str!("../../../../../docs/research/data/midi-cc-laws.csv");
        for number in [
            12, 35, 36, 40, 41, 44, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 68, 69, 71, 73, 74,
            76, 77, 79,
        ] {
            let prefix = format!("{number},");
            let row = table.lines().find(|l| l.starts_with(&prefix)).unwrap();
            assert!(row.ends_with(",0"), "{row}");
        }
    }

    #[test]
    fn octave_controllers_move_their_section_within_the_engine_reach() {
        let mut e = engine();
        for c in [ORGAN_OCTAVE, PIANO_OCTAVE, SYNTH_OCTAVE] {
            cc(&mut e, c, 127);
        }
        let got = (
            e.organ_a.octave_shift,
            e.piano_a.octave_shift,
            e.synth_a.octave_offset,
        );
        assert_eq!(got, (2, 2, 3));
        cc(&mut e, SYNTH_OCTAVE, 54);
        assert_eq!(e.synth_a.octave_offset, -1);
        assert_eq!(e.organ_b.octave_shift, 0, "layer B is not focused");
    }

    #[test]
    fn pans_name_their_layer_and_glide_follows_the_program_law() {
        let mut e = engine();
        cc(&mut e, SYNTH_PAN_A, 0);
        cc(&mut e, SYNTH_PAN_B, 127);
        cc(&mut e, SYNTH_PAN_C, 64);
        let pans = [&e.synth_a, &e.synth_b, &e.synth_c].map(|s| s.layer_pan);
        assert_eq!(pans, [-60, 60, 0]);
        cc(&mut e, GLIDE, 127);
        assert_eq!(e.synth_a.glide_sec, GLIDE_MAX_SEC_PER_OCTAVE);
        cc(&mut e, GLIDE, 0);
        assert_eq!(e.synth_a.glide_sec, 0.0);
    }

    #[test]
    fn amounts_and_rates_move_the_field_and_the_morph_base() {
        let mut e = engine();
        for c in [OSC_CTRL, FILTER_ENV_AMOUNT, LFO_AMOUNT, LFO_RATE] {
            cc(&mut e, c, 127);
        }
        let (s, m) = (&e.synth_a, &e.synth_morph[0]);
        assert_eq!((s.fm_amount, m.osc_ctrl.base), (1.0, 1.0));
        assert_eq!((s.filter_env_amount, m.env_amount.base), (1.0, 1.0));
        assert_eq!((s.lfo_amount, m.lfo_amount.base), (1.0, 1.0));
        assert_eq!(s.lfo_rate_hz, LFO_RATE_HZ_TABLE[127]);
        assert_eq!(m.lfo_rate.base, 1.0);
        assert_eq!(
            e.synth_b.filter_env_amount,
            engine().synth_b.filter_env_amount
        );
    }

    #[test]
    fn arpeggiator_run_rate_and_range() {
        let mut e = engine();
        e.synth_a.arp_direction = 1;
        cc(&mut e, ARP_RUN, 127);
        assert_eq!(e.synth_a.arp_mode, ArpMode::Down);
        cc(&mut e, ARP_RATE, 127);
        assert_eq!(e.synth_a.arp_rate_bpm, arp_bpm_from_raw(127));
        assert_eq!(e.synth_a.perf.arp_division, ClockDivision::from_index(8));
        cc(&mut e, ARP_RANGE, 127);
        assert_eq!(e.synth_a.arp_range_raw, 127);
        assert!(e.synth_a.arp_octave_range > 1);
        e.synth_a.arp_mode = ArpMode::Gate;
        cc(&mut e, ARP_RANGE, 0);
        assert_eq!(e.synth_a.perf.gate_env, 0.0);
        assert_eq!(e.synth_a.arp_range_raw, 127, "Gate takes the hardness only");
        cc(&mut e, ARP_RUN, 0);
        assert_eq!(e.synth_a.arp_mode, ArpMode::Off);
    }

    #[test]
    fn the_default_the_ctrl_filter_and_the_channel_block_them() {
        let mut off = Stage4Engine::new(48_000.0);
        let mut send_only = engine();
        send_only.midi_menu.ctrl = MidiMode::Send;
        for e in [&mut off, &mut send_only] {
            cc(e, SYNTH_OCTAVE, 127);
            assert_eq!(e.synth_a.octave_offset, 0);
        }
        let mut e = engine();
        e.handle_midi(MidiEvent::ControlChange {
            channel: 3,
            controller: SYNTH_OCTAVE,
            value: 127,
        });
        assert_eq!(e.synth_a.octave_offset, 0);
    }

    #[test]
    fn they_are_off_by_default_and_the_flag_reaches_the_engine() {
        use crate::render_opts::FirmwareOptions;
        for o in [
            FirmwareOptions::default(),
            FirmwareOptions::firmware_all(),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!o.appendix_cc);
        }
        let flag = ["--firmware-appendix-cc".to_string()];
        let on = FirmwareOptions::from_args(&flag).unwrap();
        assert!(on.appendix_cc && on.summary().contains("firmware-appendix-cc"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(!e.appendix_midi_cc);
        on.apply_to(&mut e);
        assert!(e.appendix_midi_cc);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.appendix_midi_cc);
    }
}
