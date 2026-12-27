//! Learn mode: which source a message stands for.

use super::Source;
use crate::midi::{cc, MidiEvent};

/// Pitch bend travel from the centre (of 8192) a learn needs, so a stick resting off-centre does
/// not bind itself.
///
/// `ASSUMED`: an eighth of one side. A controller whose resting stick still trips it, or whose
/// bend cannot reach it, would show the value is wrong.
const BEND_TRAVEL: u16 = 1024;

/// Aftertouch pressure a learn needs, so leaning on a held key does not bind itself.
///
/// `ASSUMED`: same reason and same test as [`BEND_TRAVEL`].
const TOUCH_PRESSURE: u8 = 32;

/// Data Entry (6 / 38) and the NRPN / RPN number selectors (98..101), standard MIDI 1.0. A
/// controller sending an NRPN starts with a selector, whose value never moves; binding any of
/// these would also swallow the NRPNs the engine applies.
const PARAMETER_NUMBER_CCS: [u8; 6] = [6, 38, 98, 99, 100, 101];

/// The source to bind when `event` arrives in learn mode, or `None` to keep waiting.
///
/// Notes are never sources. Bank Select is skipped because controllers send it just before a
/// Program Change, so are the parameter number messages above, and the channel mode messages
/// (CC120..127) are never bound.
pub fn capture(event: MidiEvent) -> Option<Source> {
    let source = match event {
        MidiEvent::ControlChange {
            channel,
            controller,
            ..
        } if !matches!(controller, cc::BANK_SELECT_MSB | cc::BANK_SELECT_LSB)
            && !PARAMETER_NUMBER_CCS.contains(&controller) =>
        {
            Source::Cc {
                channel: Some(channel),
                controller,
            }
        }
        MidiEvent::PitchBend { channel, value } if value.abs_diff(8192) >= BEND_TRAVEL => {
            Source::PitchBend {
                channel: Some(channel),
            }
        }
        MidiEvent::ChannelAftertouch { channel, pressure } if pressure >= TOUCH_PRESSURE => {
            Source::Aftertouch {
                channel: Some(channel),
            }
        }
        MidiEvent::ProgramChange { channel, program } => Source::ProgramChange {
            channel: Some(channel),
            program,
        },
        _ => return None,
    };
    source.is_valid().then_some(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_the_channel_and_number_of_a_moved_control() {
        let event = MidiEvent::ControlChange {
            channel: 4,
            controller: 74,
            value: 1,
        };
        assert_eq!(
            capture(event),
            Some(Source::Cc {
                channel: Some(4),
                controller: 74
            })
        );
    }

    #[test]
    fn ignores_notes_bank_select_channel_mode_and_resting_controls() {
        let control = |controller| MidiEvent::ControlChange {
            channel: 0,
            controller,
            value: 64,
        };
        for event in [
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 90,
            },
            control(cc::BANK_SELECT_MSB),
            control(cc::BANK_SELECT_LSB),
            control(6),
            control(38),
            control(98),
            control(99),
            control(100),
            control(101),
            control(cc::ALL_NOTES_OFF),
            MidiEvent::PitchBend {
                channel: 0,
                value: 8192 + BEND_TRAVEL - 1,
            },
            MidiEvent::ChannelAftertouch {
                channel: 0,
                pressure: TOUCH_PRESSURE - 1,
            },
        ] {
            assert_eq!(capture(event), None, "{event:?}");
        }
        assert!(capture(MidiEvent::PitchBend {
            channel: 0,
            value: 8192 - BEND_TRAVEL
        })
        .is_some());
    }
}
