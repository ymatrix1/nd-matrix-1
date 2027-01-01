# A repeated Note On for a held key

- **Checked:** 2026-12-31, OS v1.66.
- **Sources (local, never committed):** the ARM images, factory programs "Smooth Lead" and "B3 Old Forest"; `tools/arm_note_restrike.py`.
- **Question:** issue #2128: a MIDI adapter loses a Note Off and the note keeps sounding, also after the key is played again. What does the firmware do with a Note On for a key it already holds?

## Result

| Layer | First Note On | Second Note On, no Note Off between | Next Note Off | Status |
|---|---|---|---|---|
| Synth | `synth_voice_event`, key status `0x0b` | posted by the MIDI parser only: no voice event, no key word, no new velocity | `0x08` on the voices of the first strike | VERIFIED (ARM run) |
| Organ B3 | `organ_key_down2` | posted only: no `organ_key_down2` | taken as the release | VERIFIED (ARM run) |
| Piano | `piano_key_event` | posted only: no `piano_key_event` | `piano_event_slot3` (the release) | VERIFIED (ARM run, no piano library: no DSP words) |
| Under sustain (synth) | as above | dropped the same way | nothing until the pedal lifts, then `0x08` | VERIFIED (ARM run) |

A second Note Off does nothing. A press after the release is normal again.

The organ and the second Note On of some runs still show DSP messages that are not key words. Their count matches what other events without a key show in the same program, and their content was not decoded.

## Engine before

`Stage4Engine` counted Note Ons per channel, key and layer, and released a layer at count zero. One lost Note Off left a count of 1 for good: each later press and release went 2, 1. Only All Notes Off, All Sound Off or PANIC cleared it. A transpose change before the second press also started the new pitch and overwrote the release pitch, stranding the first.

## Implications

The engine drops a Note On (velocity above 0) for a key the channel already holds on any layer (`engine/midi_dispatch.rs`). The next Note Off releases it.

## Not covered

- Not run on the LLE, on hardware, on the Extern section, or with the same key on two channels. The engine keeps two channels apart, The plugin's default `OmniSplit` mode merges every channel nothing listens to into the Global channel; the engine keeps the key down until every one of those channels releases it (D2143). That rule is not firmware evidence.
- A lost sustain or sostenuto release needs no change: the pedals are positions, not counts, so the next pedal message corrects them.
- Running status: the app gets whole messages from the MIDI driver (`midir`); `MidiEvent::from_bytes` ignores bytes without a status byte. The firmware parser's running status was not tested.
- If the route of a held key changes (plugin MIDI mode, channel setup, Local Control off), its Note Off can miss the hold: the next press is then silent and its release clears it.
- A lost Note Off with no second press still sustains until the key is pressed and released again, or PANIC.
