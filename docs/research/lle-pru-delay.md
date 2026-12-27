# The delay memory of the piano and synth units in the LLE

- **Checked:** 2026-12-25 (`main` plus the branch of this note, OS v1.66, release build)
- **Sources (local, never committed):** OS v1.66 ARM and FX images, factory bank `.ns4b`, `lle_engine_run`, `tools/pru_delay.py`, `tools/pru_emu.py`, the FX receive and transmit descriptors (`tests/fw_route_descriptors.rs`). Follows [fx-delay-pru](fx-delay-pru.md).
- **Question:** why does a full-wet delay on a piano or synth unit return no echo in the LLE, and what must run for it?

## 1. The path

| Step | Data | How known | Tag |
|---|---|---|---|
| The ARM's EDMA writes 64 bytes a frame from a serial port into two linked 2 MB rings at `0xC1C00000`, `0xC1E00000` | the line words of the FX cores | the PaRAM sets the boot writes (sets 2, 126, 127) | VERIFIED |
| PRU0 reads two taps a unit from the ring and builds a 152 byte frame in its data RAM | taps and cross-fade weights | the program run on marked memory | VERIFIED |
| EDMA sends the frame back to the port (sets 3, 124, 125) | 38 words | PaRAM | VERIFIED |
| Frame layout, one half per FX core: units 0 to 2 (synth) `A0 B0 A1 B1` each, units 3 and 4 (piano) `A B` each, five 16 bit weights | 12 + 4 + 3 = 19 words | the program; FX core 1 receives 19 words | VERIFIED |
| Core 1 takes its write and read pointers from `DM(0xC0451)`, `DM(0xC0452)`; core 2 from `DM(0xC03D4)`, `DM(0xC03D5)` | buffers `0xC0180` (lines out), `0xC0270` (taps in) | watches on `lle_engine_run` | VERIFIED |
| One slot a DSP frame: two transmit buffers 20 words apart and two receive buffers 40 words apart serve the two frames of a tone pass | a synth unit has two samples a slot | descriptors; the echo lag of s3 | VERIFIED |

The LLE ran none of it: a delay wrote its line words and never got a tap.

## 2. What the LLE runs (`nord_lle::pru`)

- The PRU0 program and the unit records are read from the booted ARM's memory at run time (`0x01C38000`, `0x01C30000`). Nothing is committed (D128).
- The interpreter is a port of `tools/pru_emu.py`. Once a frame it builds the 38 words; both ping and pong receive buffers are written. After the pass the 8 line words of each core go into the ring slot of their frame.
- The program's initialisation clears the unit records, so the ARM's words are copied after it and again every frame.
- Needs `--fx-routing firmware` at the firmware FX pass rate (one FX pass a tone pass). `lle_engine_run` runs it by default there (D1748); `NS4_LLE_PRU_DELAY=0` opts out, and `=1` without the routing and rate is refused.

**ASSUMED:**

| Item | Why it is plausible | What would confirm it |
|---|---|---|
| Order of the two blocks against a pass | the lag of s3 is within 6 samples of the firmware's | a trace of the port's frame sync |
| FX core 2 reads its half from the start of its 21 word buffer | core 1's 19 words match exactly | a delay on a core 2 unit |
| 1 s of PRU frames when a record changes before any line word was sent | on the instrument a program is loaded long before a key | an Analog delay recorded right after a program change |

## 3. Result

J3 Super Sawz (synth unit, mix 127, 20 ms), delay only, against the same program with the effects off (`NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`). EMPIRICAL, one run each.

| Delay mode | Echo lag, samples at `2F` | Gain | Residual |
|---|---:|---:|---:|
| Digital (mode set to 0 in a local copy) | 1740.5 | 1.003 | -28 dB |
| Analog (as stored) | 1743 | 0.970 | -22 dB |
| Before this change | no echo | | |

The record holds `lenA = 1736` (20 ms at `2F`), and the routine adds 2 ([fx-delay-time](fx-delay-time.md)): 1738 expected. The 2.5 samples left in Digital mode are **open**. The harness keeps every second output sample, so an odd lag shows as half a frame.

In the census J3 Super Sawz goes from silent to a comparison (level +4.6 dB, colour 1.9 dB, tail +2.9 dB). Its width gap (-24 dB) is there with the effects off too: the synth source. The other fw-routing rows of [census-worst-programs-1224](census-worst-programs-1224.md) keep their level and colour within 0.1 dB.

### The piano delays (2026-12-26, after #1575)

#1575 plays a piano on the firmware routing (`--smp-gates`, a stand-in, [lle-mixed-program-piano](lle-mixed-program-piano.md)). The two piano programs were run that way (`mark_mixed_piano(work, every_piano=True)`, then the census with the three switches), native re-rendered from the same `main`. EMPIRICAL.

| Program | Colour dB | Tail dB | Width dB | Level gap, effects on / off (raw) | Effects-off colour dB |
|---|---:|---:|---:|---:|---:|
| DistantGrand | 2.3 | -6.3 | 0.9 | 5.9 / 6.3 | 0.1 |
| RoomUpright Whl | 1.7 | -4.2 | 1.5 | 3.8 / 6.4 | 0.1 |

Both were silent. The raw level gap holds the unknown oracle scale of this configuration, so it is not read as a level error.

Rotor Clav and Rotor EP stay silent this way too: To Rotary is still not played.

## Implications

- Delay programs on synth units can be judged by the LLE with its default settings (D1742, D1744, D1748).
- Piano programs reach the path only on the firmware routing (`--smp-gates`). The census default still runs a piano-only program on the bus tap, where its delay returns no echo.

## Follow-ups

- The 2.5 samples of s3.
- A feedback delay with several repeats against the native port.
- The piano oracle on the firmware routing as the census default.
- The To Rotary route of a piano.
