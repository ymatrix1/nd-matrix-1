//! Host parameters of what one Extern layer sends (manual OS v1.6x p.46-47, p.62-64): mode,
//! channel, Bank Select, Program, the two user CCs and Send On Load.
//!
//! IDs are additive: `midix_{xon,xch,msb,lsb,prg,cc1,cc2,cv1,cv2,sol}_1..3`. Defaults equal
//! `ExternState::default()`, so an untouched host leaves every Synth layer playing audio and sends
//! nothing. Menu entries: MIDI page 6 (channel) and Extern pages 3-7 and 13; CC VAL 1 / 2 are
//! the Synth display dials and EXTERN (Shift+Mode) is `xon`.

use crate::program_hold::Gate;
use nih_plug::prelude::*;
use nord_core::engine::Stage4Engine;

fn int(name: &str, min: i32, max: i32, default: i32) -> IntParam {
    IntParam::new(name, default, IntRange::Linear { min, max })
}

/// What Extern layer `0..3` sends.
#[derive(Params)]
pub struct ExternOutParams {
    /// EXTERN mode: the Synth layer sends MIDI and renders no audio (default Off).
    #[id = "xon"]
    pub enabled: BoolParam,
    /// Extern Channel: 0 = Off, 1..16 (defaults 13, 14, 15).
    #[id = "xch"]
    pub channel: IntParam,
    /// Bank Select MSB, -1 = "--" (Off, default).
    #[id = "msb"]
    pub bank_msb: IntParam,
    /// Bank Select LSB, -1 = "--" (Off, default).
    #[id = "lsb"]
    pub bank_lsb: IntParam,
    /// Program Change number.
    #[id = "prg"]
    pub program: IntParam,
    /// Controller number of CC VAL 1 (default 2).
    #[id = "cc1"]
    pub cc1: IntParam,
    /// Controller number of CC VAL 2 (default 2).
    #[id = "cc2"]
    pub cc2: IntParam,
    /// CC VAL 1.
    #[id = "cv1"]
    pub value1: IntParam,
    /// CC VAL 2.
    #[id = "cv2"]
    pub value2: IntParam,
    /// Send On Load (default Off).
    #[id = "sol"]
    pub send_on_load: BoolParam,
}

impl ExternOutParams {
    /// Parameters of layer `i` (`0..3`).
    ///
    /// VERIFIED: channel defaults 13/14/15 are the firmware's parameter table
    /// (`Edt_Sys_kMIDIExtA..C` in `docs/research/arm-edit-params.csv`, read by
    /// `channel_defaults_are_the_firmware_parameter_table`).
    /// ASSUMED: Bank Select Off and CC number 2. The table holds the CC number default 3; that 0
    /// means Off in that parameter is not confirmed.
    pub fn new(i: usize) -> Self {
        Self {
            enabled: BoolParam::new("Extern Mode", false),
            channel: int("Extern Channel", 0, 16, 13 + i as i32),
            bank_msb: int("Extern Bank MSB", -1, 127, -1),
            bank_lsb: int("Extern Bank LSB", -1, 127, -1),
            program: int("Extern Program", 0, 127, 0),
            cc1: int("Extern CC 1 Number", 0, 119, 2),
            cc2: int("Extern CC 2 Number", 0, 119, 2),
            value1: int("Extern CC 1 Value", 0, 127, 0),
            value2: int("Extern CC 2 Value", 0, 127, 0),
            send_on_load: BoolParam::new("Extern Send On Load", false),
        }
    }

    /// Writes layer `i` into the engine. No allocation; audio-thread safe.
    ///
    /// A value the host moves while the layer is already in Extern mode is transmitted, as
    /// turning the dial does. Switching the mode on (also on a rebuilt engine or a project
    /// load) stores the values without transmitting them.
    pub fn sync_to_engine(&self, engine: &mut Stage4Engine, i: usize) {
        self.sync_gated(engine, i, Gate::OPEN);
    }

    /// [`Self::sync_to_engine`] writing a setting a program stores only when `g` lets the host
    /// drive it. The channel is a MIDI menu setting and is always the host's.
    pub(crate) fn sync_gated(&self, engine: &mut Stage4Engine, i: usize, g: Gate) {
        let was_on = engine.extern_out.layers[i].enabled;
        let on = if g.open(&self.enabled) {
            self.enabled.value()
        } else {
            was_on
        };
        if !on {
            // Releases the sounding notes on the channel they were sent on.
            engine.set_layer_extern(i, false);
        }
        let channel = u8::try_from(self.channel.value() - 1).ok();
        if engine.extern_out.layers[i].channel != channel {
            engine.extern_all_notes_off(i);
        }
        let bank = |p: &IntParam| u8::try_from(p.value()).ok();
        let byte = |p: &IntParam| p.value().clamp(0, 127) as u8;
        let now = engine.extern_out.layers[i];
        let layer = &mut engine.extern_out.layers[i];
        layer.channel = channel;
        g.with(&self.bank_msb, |_| layer.bank_msb = bank(&self.bank_msb));
        g.with(&self.bank_lsb, |_| layer.bank_lsb = bank(&self.bank_lsb));
        g.with(&self.cc1, |_| layer.cc_numbers[0] = byte(&self.cc1));
        g.with(&self.cc2, |_| layer.cc_numbers[1] = byte(&self.cc2));
        g.with(&self.send_on_load, |v| layer.send_on_load = v);
        let pick = |p: &IntParam, engine: u8| if g.open(p) { byte(p) } else { engine };
        let program = pick(&self.program, now.program);
        let values = [
            pick(&self.value1, now.cc_values[0]),
            pick(&self.value2, now.cc_values[1]),
        ];
        if on && was_on {
            for (slot, value) in values.into_iter().enumerate() {
                if engine.extern_out.layers[i].cc_values[slot] != value {
                    engine.extern_set_cc_value(i, slot, value);
                }
            }
            if engine.extern_out.layers[i].program != program {
                engine.extern_set_program(i, program);
            }
        } else {
            layer.program = program;
            layer.cc_values = values;
            if on {
                engine.set_layer_extern(i, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::engine::{ExternState, MidiOut};
    use nord_core::midi::MidiEvent;

    fn drain(e: &mut Stage4Engine) -> Vec<MidiOut> {
        std::iter::from_fn(|| e.pop_midi_out()).collect()
    }

    fn on(i: usize) -> ExternOutParams {
        ExternOutParams {
            enabled: BoolParam::new("x", true),
            ..ExternOutParams::new(i)
        }
    }

    #[test]
    fn defaults_equal_the_engine_state() {
        let default = ExternState::default();
        let mut e = Stage4Engine::new(48_000.0);
        for i in 0..3 {
            ExternOutParams::new(i).sync_to_engine(&mut e, i);
        }
        assert_eq!(e.extern_out.layers, default.layers);
        assert!(drain(&mut e).is_empty());
    }

    #[test]
    fn switching_on_is_silent_and_later_moves_transmit() {
        let mut e = Stage4Engine::new(48_000.0);
        let mut p = on(0);
        p.program = int("p", 0, 127, 5);
        p.value1 = int("v", 0, 127, 9);
        p.sync_to_engine(&mut e, 0);
        assert!(e.extern_out.layers[0].enabled);
        assert_eq!(e.extern_out.layers[0].program, 5);
        assert!(drain(&mut e).is_empty(), "nothing is sent on enable");
        p.sync_to_engine(&mut e, 0);
        assert!(drain(&mut e).is_empty(), "an unmoved value is not resent");

        p.value2 = int("v", 0, 127, 64);
        p.program = int("p", 0, 127, 6);
        p.bank_msb = int("b", -1, 127, 1);
        p.sync_to_engine(&mut e, 0);
        assert_eq!(
            drain(&mut e),
            vec![
                MidiOut::control_change(12, 2, 64),
                MidiOut::control_change(12, 0, 1),
                MidiOut::program_change(12, 6),
            ]
        );
    }

    #[test]
    fn channel_change_and_switch_off_release_on_the_old_channel() {
        let mut e = Stage4Engine::new(48_000.0);
        let mut p = on(0);
        p.sync_to_engine(&mut e, 0);
        let play = |e: &mut Stage4Engine| {
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            });
        };
        play(&mut e);
        assert_eq!(drain(&mut e)[0].bytes()[0], 0x9C);
        p.channel = int("c", 0, 16, 3);
        p.sync_to_engine(&mut e, 0);
        assert_eq!(drain(&mut e), vec![MidiOut::note_off(12, 60)]);
        e.handle_midi(MidiEvent::NoteOff {
            channel: 0,
            note: 60,
            velocity: 0,
        });
        play(&mut e);
        assert_eq!(drain(&mut e)[0].bytes()[0], 0x92);
        p.enabled = BoolParam::new("x", false);
        p.sync_to_engine(&mut e, 0);
        assert_eq!(drain(&mut e), vec![MidiOut::note_off(2, 60)]);
        assert!(!e.extern_out.layers[0].enabled);
    }

    #[test]
    fn channel_zero_is_off() {
        let mut e = Stage4Engine::new(48_000.0);
        let mut p = on(2);
        p.channel = int("c", 0, 16, 0);
        p.sync_to_engine(&mut e, 2);
        assert_eq!(e.extern_out.layers[2].channel, None);
    }

    #[test]
    fn channel_defaults_are_the_firmware_parameter_table() {
        let table = include_str!("../../../../docs/research/arm-edit-params.csv");
        for (i, name) in ["A", "B", "C"].into_iter().enumerate() {
            let name = format!("Edt_Sys_kMIDIExt{name}");
            let row = table
                .lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .find(|c| c.get(3) == Some(&name.as_str()))
                .expect("the parameter is in the table");
            let default: i32 = row[6].parse().unwrap();
            assert_eq!(ExternOutParams::new(i).channel.value(), default, "{name}");
        }
    }
}
