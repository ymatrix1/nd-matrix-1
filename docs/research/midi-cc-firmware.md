# Incoming MIDI CC and NRPN in the firmware

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 ARM image (`bank0_CODE.bin`, `bank0_SRAM.bin`), the ARM harness (`tools/arm_keydown.py` rig), `docs/research/arm-edit-params.csv` (parameter names). Derived numbers and names only.
- **Question:** which edit parameter does each incoming controller write, and how is an NRPN value scaled?

```bash
uv run --with unicorn python tools/arm_midi_cc.py target/fw_unpacked/bank0_CODE.bin \
    target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap --csv docs/research/data/midi-cc-firmware.csv
```

## 1. Method

Each controller is sent on UART2, channel 1, to the settled firmware. Every edit value cell of every layer is read before and after, each controller from the settled state. CC 1..119 are sent with values 100 and 20 (without bank select, data entry, RPN and channel mode numbers). NRPN MSB 0..5, all LSB, values 127, 0, 64, 22, 32 as CC99, CC98, CC6 = 0, CC38 = value.

## 2. Result

| Finding | Status |
|---|---|
| 69 CC and 46 NRPN numbers write a parameter; the list is `data/midi-cc-firmware.csv` | VERIFIED (run) |
| Layer levels: CC 13, 14 (Organ A, B), 34, 63 (Piano A, B), 43, 37, 39 (Synth A, B, C), raw 0..127 | VERIFIED (run), same numbers as the manual |
| NRPN value: `min + floor(v * (max - min + 1) / 128)` for ranges of at most 128 steps, 238 observations, 0 differ | VERIFIED (run) |
| NRPN 3:4 (sample id) and 3:3 (waveform) take the raw value | VERIFIED (run) |
| NRPN data is 14 bit: `CC6 * 128 + CC38` (sample id 384 from CC6 = 3) | VERIFIED (run, one case) |
| The value is written once CC6 and CC38 have both arrived, in either order; the selection is then used up | VERIFIED (run, `RULES` in the tool) |
| NRPN 3:16: 0 Poly, 1 Mono, 2 Legato (the legato DSP word `0xE0024`) | VERIFIED (run, one layer, `LEGATO_WORDS` in the tool) |

## 3. Limits

- Only the focused layer of a section is followed for per layer parameters.
- A parameter is missed when both probe values equal what it already held.
- Controllers that write no edit cell (mod wheel, pedals, volume, rotor, compressor) do not show. The effect numbers are among them; their parameters and value laws are in [midi-cc-open-controllers](midi-cc-open-controllers.md) section 5.
- One channel, default menu settings. The CC receive filters were not varied.

## Implications

The engine acts on the level CCs and on the NRPNs that have an engine setting (`engine/midi_nrpn.rs`). Not applied: vibrato type and enable (2:19, 2:20, 2:24, 2:25), piano selection (2:32..34), effects (2:64, 2:65, 2:80, 2:81), oscillator selection (3:0..4, 3:8), vibrato delay (3:20), arpeggiator mode and direction (3:72, 3:74), and most other CC rows.

## Follow-ups

- Decide which of the remaining CC rows the engine should follow.
- Run again with the other layers focused, and on a real keyboard.
