# Behaviour the firmware has and the manual does not describe: inventory and the MIDI controllers

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 ARM images (`target/fw_unpacked/`), the ARM harness (`tools/arm_keydown.py` rig) driven by `tools/arm_midi_cc_laws.py`; strings of `bank0_CODE` and `bank1_CODE`; the Nord Stage 4 User Manual v1.6X Edition N (`.reference/`, Appendix II p.68-70 and the MIDI, menu and pedal chapters).
- **Question:** what does the firmware do that the manual does not say, and which of it changes what a player hears or does?

## 1. MIDI controllers (swept: CC 0..127)

[midi-cc-firmware](midi-cc-firmware.md) measured the same CC numbers independently, with NRPN, and agrees on the mappings both see. This note adds CC10, 106 and 111, which write no value cell that sweep reads, and the CC value laws.

`arm_midi_cc_laws.py map` sends every controller (values 100 and 0) and records the panel parameters the value store is set to. 87 controllers set a parameter. Most match Appendix II. The differences:

| CC | Firmware | Manual | Engine before | Now |
|---:|---|---|---|---|
| 10 | Stereo balance of every output pair (no parameter: FX core words) | not listed | ignored | ported |
| 45 | Synth Vibrato **Rate**, `0..127` | "Vibrato Amount" | ignored | ported |
| 46 | Synth Vibrato **Amount**, `0..50` | "Vibrato Rate" | ignored | ported |
| 58 | Synth Osc Envelope Amount, `-60..60` | not listed | ignored | ported |
| 78 | Synth KB Hold on / off | not listed | ignored | ported |
| 106 | Amp Drive | prints `101`, which sets nothing | ignored | ported |
| 111 | Rotary speaker on / off | not listed | ignored | ported |
| 26, 27 | Arpeggiator Group, LFO Group (which layers later edits reach) | not listed | ignored | not ported: no sound of its own |
| 84 | `kFxEnable` of the Piano and Synth layers, `>= 64` on | not listed | ignored | open: what it mutes is not traced |
| 91, 105 | Piano / Synth "effects section mode" | not listed | ignored | open: meaning not traced |
| 114 | Posts a pedal event, subtype 3 ([pedals-firmware](pedals-firmware.md) s2) | not listed | ignored | open: no effect seen |

Controllers the manual lists and the engine does not wire yet (envelopes, levels, pans, scene and section switches, delay, EQ and more) are documented behaviour and are not part of this note ([midi-cc-firmware](midi-cc-firmware.md) has the full list).

### 1.1 Value laws (VERIFIED, ARM run)

One law covers the knobs measured: `param = min + (v * (max - min + 1)) >> 7`.

| Check | Result | Command |
|---|---|---|
| CC45 (`0..127`), CC46 (`0..50`), CC58 (`-60..60`), all 128 values | 0 values off | `arm_midi_cc_laws.py laws` |
| CC78, CC111 | switch at `>= 64` | value store calls only on a crossing |
| CC10, all 128 values | left `min(127 - v, 63) / 63`, right `min(v, 64) / 64` of the centre word; max error 8.9e-8 | `arm_midi_cc_laws.py pan` |

CC10 writes 14 words: FX core 1 `0xC2781/2`, `0xC2790/1` and core 2 `0xC26E1/2`, `0xC26F0/1` (centre 1.14), core 2 `0xC26FF..0xC2700`, `0xC270E/F`, `0xC271D/E` (centre 0.25). The lower address of a pair is the left side.

CC106: each of the values 0..3 sets the parameter again, so the scale is finer than a switch; `0..127` one to one is **ASSUMED** (the value cell is not readable).

### 1.2 Limits

- The harness program has Synth layer A in focus. A synth or amp controller reaches that layer only; `CC115` with a focus value did not move the target in the harness. The engine has no focus state and applies them to every layer (**ASSUMED**, as `CC59` / `CC60`).
- Whether PANIC resets CC10 was not run. The engine keeps it, as it keeps the volume (**ASSUMED**).
- Which physical output each of the seven pairs is, is not traced. The engine balances both of its output pairs (**ASSUMED**).
- The engine smooths CC10 with the CC7 gate pole (**ASSUMED**).

## 2. The rest of the inventory

| Area | Evidence | Plays or changes sound | State |
|---|---|---|---|
| Poly key pressure (`0xA0`) | The MIDI sink posts an event of the channel pressure class with the note number (`0xC008554C`) | possibly | consumer not traced |
| System exclusive | The parser collects `F0..F7` into a buffer ([keybed-link](keybed-link.md) F4) | unknown | consumer not traced |
| Factory test mode | `bank1` image strings: keyboard calibration, button, dial, ADC, OLED, flash, EEPROM, jack and heat tests | no (service only) | entry not traced; not ported |
| Developer settings | Parameter names ending `_DEV` (fixed piano key and velocity, piano play mode, seamless mode, sample cycle count, synth preset store) | unknown | no menu row found in the strings; not ported |
| Pedal, sustain, soft pedal value laws; MIDI volume taper; tap tempo rule; key gesture timings | [pedals-firmware](pedals-firmware.md), [arm-control-laws](arm-control-laws.md), [master-clock-tap](master-clock-tap.md), [firmware-gesture-timings](firmware-gesture-timings.md) | yes | already covered by earlier work |

Every key alone and with Shift was swept earlier and showed nothing outside the manual's menus and functions ([arm-oled-render](arm-oled-render.md) s12; 42 keys are silent there and could not be judged). Not done: other chords and power-on keys, and a pass over the DSP images for features with no panel control. The strings table of the menus showed no menu item of audible effect that the manual lacks, but that was read by eye.

## Implications

- A controller or DAW that uses these numbers now moves the same parameters as on the instrument.
- Appendix II cannot be trusted for CC45, CC46 and CC101 / 106.

## Update 2026-12-29

CC 84, 91, 105, 114, poly pressure and SysEx are traced in [midi-cc-open-controllers](midi-cc-open-controllers.md): poly pressure acts as channel aftertouch.

## Follow-ups

- Wire the controllers the manual lists and the engine ignores.
- Power-on key and two-key chord sweep with `tools/arm_screens.py`.
