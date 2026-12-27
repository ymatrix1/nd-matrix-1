//! The bindings as the audio thread reads them: a fixed-size value, no heap, no lock.

use super::{Binding, Source, MAX_BINDINGS};
use crate::midi::MidiEvent;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    source: Source,
    target: u16,
    min: f32,
    max: f32,
    invert: bool,
    /// Program change buttons only: the control is at the far end.
    on: bool,
}

const EMPTY: Slot = Slot {
    source: Source::PitchBend { channel: None },
    target: 0,
    min: 0.0,
    max: 0.0,
    invert: false,
    on: false,
};

/// Compiled [`super::MidiMap`]. `Copy`, so it can cross to the audio thread by value through a
/// preallocated queue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BindingTable {
    slots: [Slot; MAX_BINDINGS],
    len: usize,
}

impl Default for BindingTable {
    fn default() -> Self {
        Self {
            slots: [EMPTY; MAX_BINDINGS],
            len: 0,
        }
    }
}

/// A range end from a file: finite and inside `0..=1`.
fn end(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

impl BindingTable {
    pub(super) fn new(bindings: &[Binding], mut resolve: impl FnMut(&str) -> Option<u16>) -> Self {
        let mut table = Self::default();
        let usable = bindings.iter().filter(|b| b.source.is_valid());
        let slots = usable.filter_map(|b| {
            Some(Slot {
                source: b.source,
                target: resolve(&b.target)?,
                min: end(b.min, 0.0),
                max: end(b.max, 1.0),
                invert: b.invert,
                on: false,
            })
        });
        for (free, slot) in table.slots.iter_mut().zip(slots) {
            *free = slot;
            table.len += 1;
        }
        table
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Runs every binding `event` matches, calling `set(target, normalized value)` for each.
    /// `true` means the message is the user's: do not pass it on to the engine.
    ///
    /// A Program Change binding starts from `min` (`max` when inverted), so its first press
    /// moves the control to the other end.
    pub fn apply(&mut self, event: MidiEvent, mut set: impl FnMut(u16, f32)) -> bool {
        let mut taken = false;
        for slot in &mut self.slots[..self.len] {
            let Some(mut position) = slot.source.position(event) else {
                continue;
            };
            if matches!(slot.source, Source::ProgramChange { .. }) {
                slot.on = !slot.on;
                position = if slot.on { 1.0 } else { 0.0 };
            }
            if slot.invert {
                position = 1.0 - position;
            }
            set(slot.target, slot.min + position * (slot.max - slot.min));
            taken = true;
        }
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::super::MidiMap;
    use super::*;

    const CC74: Source = Source::Cc {
        channel: None,
        controller: 74,
    };

    fn control(value: u8) -> MidiEvent {
        MidiEvent::ControlChange {
            channel: 0,
            controller: 74,
            value,
        }
    }

    fn run(table: &mut BindingTable, event: MidiEvent) -> (bool, Vec<(u16, f32)>) {
        let mut sets = Vec::new();
        let taken = table.apply(event, |t, v| sets.push((t, v)));
        (taken, sets)
    }

    fn table(bindings: &[Binding]) -> BindingTable {
        let mut map = MidiMap::default();
        for b in bindings {
            map.bind(b.clone()).unwrap();
        }
        map.compile(|id| id.parse().ok())
    }

    #[test]
    fn range_and_invert_shape_the_value_and_one_source_drives_several_controls() {
        let mut narrowed = Binding::new(CC74, "1");
        (narrowed.min, narrowed.max) = (0.25, 0.75);
        let mut inverted = narrowed.clone();
        inverted.target = "2".into();
        inverted.invert = true;
        let mut t = table(&[narrowed, inverted]);
        assert_eq!(run(&mut t, control(0)), (true, vec![(1, 0.25), (2, 0.75)]));
        assert_eq!(
            run(&mut t, control(127)),
            (true, vec![(1, 0.75), (2, 0.25)])
        );
    }

    #[test]
    fn unmatched_and_unresolved_messages_keep_the_firmware_meaning() {
        let mut t = table(&[Binding::new(CC74, "not a number")]);
        assert!(t.is_empty());
        assert_eq!(run(&mut t, control(5)), (false, vec![]));
    }

    #[test]
    fn program_change_flips_between_the_ends() {
        let source = Source::ProgramChange {
            channel: None,
            program: 9,
        };
        let press = MidiEvent::ProgramChange {
            channel: 0,
            program: 9,
        };
        let mut plain = table(&[Binding::new(source, "1")]);
        let mut inverted = Binding::new(source, "1");
        inverted.invert = true;
        let mut inverted = table(&[inverted]);
        for (a, b) in [(1.0, 0.0), (0.0, 1.0), (1.0, 0.0)] {
            assert_eq!(run(&mut plain, press).1, vec![(1, a)]);
            assert_eq!(run(&mut inverted, press).1, vec![(1, b)]);
        }
    }

    #[test]
    fn a_hand_edited_file_cannot_push_a_control_out_of_range() {
        let mut wild = Binding::new(CC74, "1");
        (wild.min, wild.max) = (f32::NAN, 7.0);
        let mut mode = Binding::new(CC74, "2");
        mode.source = Source::Cc {
            channel: None,
            controller: 123,
        };
        let mut t = table(&[wild, mode]);
        assert_eq!(run(&mut t, control(127)).1, vec![(1, 1.0)]);
    }
}
