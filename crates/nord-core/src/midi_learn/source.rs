//! What a binding listens to, and how a MIDI message reads as a normalized position.

use crate::midi::{cc, MidiEvent};
use serde::{Deserialize, Serialize};

/// A physical control as seen on the wire. `channel` is `0..16`; `None` is any channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Source {
    Cc {
        #[serde(default)]
        channel: Option<u8>,
        controller: u8,
    },
    PitchBend {
        #[serde(default)]
        channel: Option<u8>,
    },
    /// Channel aftertouch.
    Aftertouch {
        #[serde(default)]
        channel: Option<u8>,
    },
    /// One program number, as a button: each receipt flips the control between the two ends.
    ProgramChange {
        #[serde(default)]
        channel: Option<u8>,
        program: u8,
    },
}

/// Centre of the 14-bit pitch bend range.
const BEND_CENTRE: u16 = 8192;

/// `0..=16383` as `0.0..=1.0` with the centre exactly at 0.5.
fn bend_position(value: u16) -> f32 {
    let value = value.min(2 * BEND_CENTRE - 1);
    if value <= BEND_CENTRE {
        f32::from(value) / f32::from(2 * BEND_CENTRE)
    } else {
        0.5 + f32::from(value - BEND_CENTRE) / f32::from(2 * (BEND_CENTRE - 1))
    }
}

impl Source {
    /// Whether this is a legal source (a hand-edited file may not be).
    pub fn is_valid(self) -> bool {
        let (channel, number) = match self {
            Self::Cc {
                channel,
                controller,
            } => (channel, controller),
            Self::PitchBend { channel } | Self::Aftertouch { channel } => (channel, 0),
            Self::ProgramChange { channel, program } => (channel, program),
        };
        // CC120..127 are MIDI channel mode messages (All Sound Off, All Notes Off, ...): a
        // binding must never swallow them.
        let mode = matches!(self, Self::Cc { .. }) && number >= cc::ALL_SOUND_OFF;
        channel.is_none_or(|c| c < 16) && number < 128 && !mode
    }

    /// The position of `event` (`0.0..=1.0`) when it comes from this source. A program change
    /// has no value and reads as 1.
    pub fn position(self, event: MidiEvent) -> Option<f32> {
        let on = |wanted: Option<u8>, got: u8| wanted.is_none_or(|w| w == got);
        match (self, event) {
            (
                Self::Cc {
                    channel,
                    controller,
                },
                MidiEvent::ControlChange {
                    channel: c,
                    controller: n,
                    value,
                },
            ) if on(channel, c) && controller == n => Some(f32::from(value.min(127)) / 127.0),
            (Self::PitchBend { channel }, MidiEvent::PitchBend { channel: c, value })
                if on(channel, c) =>
            {
                Some(bend_position(value))
            }
            (
                Self::Aftertouch { channel },
                MidiEvent::ChannelAftertouch {
                    channel: c,
                    pressure,
                },
            ) if on(channel, c) => Some(f32::from(pressure.min(127)) / 127.0),
            (
                Self::ProgramChange { channel, program },
                MidiEvent::ProgramChange {
                    channel: c,
                    program: p,
                },
            ) if on(channel, c) && program == p => Some(1.0),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_bend_ends_and_centre_are_exact() {
        let source = Source::PitchBend { channel: None };
        for (value, position) in [(0, 0.0), (BEND_CENTRE, 0.5), (16383, 1.0)] {
            let event = MidiEvent::PitchBend { channel: 3, value };
            assert_eq!(source.position(event), Some(position));
        }
    }

    #[test]
    fn channel_and_number_must_match() {
        let source = Source::Cc {
            channel: Some(2),
            controller: 74,
        };
        let event = |channel, controller| MidiEvent::ControlChange {
            channel,
            controller,
            value: 127,
        };
        assert_eq!(source.position(event(2, 74)), Some(1.0));
        assert_eq!(source.position(event(1, 74)), None);
        assert_eq!(source.position(event(2, 75)), None);
        let touch = MidiEvent::ChannelAftertouch {
            channel: 2,
            pressure: 127,
        };
        assert_eq!(source.position(touch), None);
        assert_eq!(
            Source::Aftertouch { channel: None }.position(touch),
            Some(1.0)
        );
    }

    #[test]
    fn channel_mode_messages_and_out_of_range_numbers_are_not_sources() {
        let cc_source = |channel, controller| Source::Cc {
            channel,
            controller,
        };
        assert!(cc_source(None, 119).is_valid());
        for bad in [
            cc_source(None, 120),
            cc_source(None, 123),
            cc_source(Some(16), 1),
            Source::ProgramChange {
                channel: None,
                program: 128,
            },
        ] {
            assert!(!bad.is_valid(), "{bad:?}");
        }
    }
}
