# The controllers left open: CC 84, 91, 105, 114, poly pressure, SysEx, and the value laws

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66 ARM images (`target/fw_unpacked/`), the ARM harness (`tools/arm_keydown.py` rig), `tools/arm_midi_cc_open.py`, `tools/arm_midi_cc_laws.py map`, capstone reads of the functions named below. Derived numbers and names only.
- **Question:** what does the firmware do with the messages [undocumented-midi-cc](undocumented-midi-cc.md) left open, and what are the value laws of the controllers it receives?

```bash
A="target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap"
uv run --with unicorn python tools/arm_midi_cc_open.py laws $A --csv docs/research/data/midi-cc-laws.csv
uv run --with unicorn python tools/arm_midi_cc_open.py consumers $A
```

## 1. Polyphonic key pressure is channel aftertouch

| Finding | Status |
|---|---|
| The MIDI parser posts `0xA0` and `0xD0` as one event class (`0xC057601C`); word `+0xC` is the note, or -1 for channel pressure | VERIFIED (disassembly, `0xC008554C` and `0xC008546C`) |
| The consumer reads the channel (`+8`) and the value (`+0x10`) of both and never the note | VERIFIED (run, `consumers`) |
| It calls the controller handler `0xC00D42C8` with source `0xD0000`; pitch bend uses `0xE0000` | VERIFIED (disassembly, `0xC0198198`) |

So a poly pressure message of any key, sounding or not, sets the aftertouch source. The run does not include an aftertouch morph; the claim rests on both messages reaching the same handler with the same words.

## 2. CC 114

The controller dispatch posts it as a pedal event, subtype 3. The pedal consumer (`0xC00D468C`) hands it to the same handler `0xC00D42C8` with its own number `0x72` (CC 64, 66 and 67 are handed on as `0x40`, `0x42`, `0x43`). It set no parameter in the settled state. What a morph or pedal assignment would do with source `0x72` was not run.

## 3. System exclusive

| Finding | Status |
|---|---|
| On `F7` the parser queues an event of class `0xC0576010` holding the four bytes after `F0` | VERIFIED (disassembly, `0xC008DAA0`) |
| For a message with the Clavia id `0x33`, only the queue dispatcher reads the event (word 0); no handler reads it | VERIFIED (run, `consumers`) |
| The class address appears as a literal only in the two producers; none in `bank0_SRAM`, `bank1_CODE`, `bank1_SRAM` | VERIFIED (byte search) |

Normal mode does not act on SysEx received on UART2. Update mode, USB transfers and a subscriber that appears in another state are not excluded.

## 4. CC 84, 91 and 105

All three are switches at `>= 64` (`laws`).

| CC | Parameter | On a change the ARM sends | Meaning |
|---:|---|---|---|
| 84 | `Edt_Com_kFxEnable`, all 10 stores that hold it | 8080 messages, sample core words ramping | switches the effects of the layers of [undocumented-midi-cc](undocumented-midi-cc.md) (Piano, Synth) off and on; which words mute what is not mapped |
| 91 | `Edt_PnoCom_kEffectsSectionModePno_private` | 40 messages in the run, FX core 1 | not established |
| 105 | `Edt_SynCom_kEffectsSectionModeSyn_private` | 60 messages in the run, FX core 1 | not established |

Not ported: the engine has no state that matches these three yet.

## 5. Value laws and the effect numbers

`param = min + (v * (max - min + 1)) >> 7` holds for all 128 values, 0 off, for every controller of [`data/midi-cc-laws.csv`](data/midi-cc-laws.csv): CC 84, 91, 105, the effect numbers below and the 25 numbers of `engine/appendix_cc`. Over the range `0..16383` (CC 94) the law is `v * 128`. The value is the fourth argument of the store setter `0xC00D051C`, which is only called on a change.

The effect numbers write no value cell that [midi-cc-firmware](midi-cc-firmware.md) reads, so they were missing from its list. `arm_midi_cc_laws.py map` shows the parameter each sets:

| CC | Parameter | Engine |
|---:|---|---|
| 86, 90 | Mod 1, Mod 2 rate | not wired |
| 89 | Mod 2 amount | not wired: the engine stores an off unit as amount 0 |
| 93, 94, 95 | Delay mix, tempo, feedback | `--firmware-appendix-cc` |
| 102, 103, 104 | EQ bass, mid, treble | not wired: same reason as CC 89 |
| 107 | EQ mid frequency | `--firmware-appendix-cc` |
| 110 | Rotary drive | `--firmware-appendix-cc` |
| 113 | Reverb amount | not wired: same reason as CC 89 |
| 30 | Reverb Global switch | not wired |

CC 15, 25, 28, 29, 96 and 101 set no parameter in that run.

## Implications

- Poly pressure is ported, opt-in (`--firmware-appendix-cc`, D2004).
- The value law of the appendix controllers is no longer `ASSUMED`. Their target (layer A, every FX chain) still is.

## Follow-ups

- Enable states in the FX chain, so that CC 89, 113 and 102..104 can be received without switching a unit on.
- Meaning of the effects section mode (CC 91, 105).
- A run with an aftertouch morph, and SysEx in the update mode.
