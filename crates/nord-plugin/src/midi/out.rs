//! Plugin MIDI output: drains the engine's fixed MIDI-out ring (Extern layers, keyboard transmit,
//! Program Change) into host note events. Allocation-free and lock-free; `process()` calls it
//! once per rendered segment.

use nih_plug::prelude::*;
use nord_core::engine::{MidiOut, Stage4Engine};

/// The host event for one outgoing wire message at sample `timing`; `None` for a status the
/// engine never emits.
pub fn to_note_event(msg: MidiOut, timing: u32) -> Option<NoteEvent<()>> {
    let [status, data1, data2] = msg.bytes();
    let channel = status & 0x0F;
    let unit = |v: u8| f32::from(v) / 127.0;
    Some(match status & 0xF0 {
        0x80 => NoteEvent::NoteOff {
            timing,
            voice_id: None,
            channel,
            note: data1,
            velocity: unit(data2),
        },
        0x90 => NoteEvent::NoteOn {
            timing,
            voice_id: None,
            channel,
            note: data1,
            velocity: unit(data2),
        },
        0xB0 => NoteEvent::MidiCC {
            timing,
            channel,
            cc: data1,
            value: unit(data2),
        },
        0xC0 => NoteEvent::MidiProgramChange {
            timing,
            channel,
            program: data1,
        },
        0xD0 => NoteEvent::MidiChannelPressure {
            timing,
            channel,
            pressure: unit(data1),
        },
        // nih-plug scales by 16383 on the way out, so this returns the same 14 bits.
        0xE0 => NoteEvent::MidiPitchBend {
            timing,
            channel,
            value: f32::from(u16::from(data1) | (u16::from(data2) << 7)) / 16_383.0,
        },
        _ => return None,
    })
}

/// Sends everything the engine has queued, stamped at sample `timing` of the current block.
pub fn send_midi_out<P>(
    engine: &mut Stage4Engine,
    context: &mut impl ProcessContext<P>,
    timing: u32,
) where
    P: Plugin<SysExMessage = ()>,
{
    while let Some(msg) = engine.pop_midi_out() {
        if let Some(event) = to_note_event(msg, timing) {
            context.send_event(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nih_plug::midi::MidiResult;

    /// Every message kind survives the round trip through nih-plug's wire encoding.
    #[test]
    fn events_encode_back_to_the_engine_bytes() {
        let messages = [
            MidiOut::note_on(12, 60, 100),
            MidiOut::note_off(12, 60),
            MidiOut::control_change(13, 74, 127),
            MidiOut::program_change(14, 5),
            MidiOut {
                status: 0xD3,
                data1: 33,
                data2: 0,
                len: 2,
            },
            MidiOut::pitch_bend(0, 0),
            MidiOut::pitch_bend(1, 8192),
            MidiOut::pitch_bend(2, 16_383),
        ];
        for msg in messages {
            let event = to_note_event(msg, 7).expect("known status");
            assert_eq!(event.timing(), 7);
            match event.as_midi() {
                Some(MidiResult::Basic(bytes)) => assert_eq!(bytes, msg.bytes(), "{msg:?}"),
                _ => panic!("{msg:?} did not encode"),
            }
        }
        assert_eq!(to_note_event(MidiOut::default(), 0), None);
    }
}
