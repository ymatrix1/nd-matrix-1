# Delay time change: the organ unit cross-fades between two taps

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 (`bank0_CODE.bin`, `bank0_SRAM.bin`, PNO core 1 flat SRAM image), the `unicorn` harness with the stage install rig (`tools/fx_enable.py`), `sharc-fx`, the factory bank `.ns4b`. Numbers only. Builds on [fx-delay-time](fx-delay-time.md), [fx-delay-line](fx-delay-line.md), [fx-unit-rates](fx-unit-rates.md).
- **Question:** what is left of the delay routine to port ("FX wiring leftovers"), and what does the firmware do when the delay time changes?

## 1. What was already ported

| Part | Switch | Note |
|---|---|---|
| Mix, feedback, time, tempo sync laws | default / `delay_time` | [fx-delay-time](fx-delay-time.md), [fx-delay-tempo](fx-delay-tempo.md) |
| `kDlyFbkFilt` all-passes, ping-pong matrix | `delay_fb_filter` (default), `delay_ping_pong` | [fx-delay-feedback-words](fx-delay-feedback-words.md) |
| Level ratio and packed line | `delay_line` | [fx-delay-line](fx-delay-line.md) |
| Analog shaper, damping, glide | `delay_analog_fw` | [fx-delay-analog](fx-delay-analog.md) |
| Feedback effects CHOR, SPACE, VIBE, FLAM, ENS | `delay_fb_*` | one note each |

## 2. Which unit gets time words

A `kDlyRateClkDiv` edit on an installed delay, ARM messages in the harness (edit, then 60 M instructions of ticks):

| Unit | Time words to the DSP |
|---|---|
| Organ (unit 3) | `c[0x16] = old`, `c[0x19] = -32768`, `c[0x15] = new`, `c[0x19] = 30.199293` at `DM 0xB28AF..B3` (PNO core 1) |
| Synth (unit 0), piano (unit 4) | none. Only the send words. The method `0xC01FF70C` writes PRU0 data RAM for them ([fx-delay-pru](fx-delay-pru.md)) |

VERIFIED (run) for the three units. So the "time-keeping variant" of [fx-delay-time](fx-delay-time.md) s3 is the organ unit's routine `0x1208D9`; `0x1206B0` (piano) and `0x1208AF` (synth) read no time words.

## 3. The fade in `0x1208D9`

`python tools/fx_delay_fade.py PNO/core1_sram.bin`:

| Item | Result | Tag |
|---|---|---|
| Weight after `n` calls | `min(30 n, 32768)` at `n` = 1, 10, 100, 1085, 1092, 1093, 1100 | VERIFIED |
| Output at weight `x` | `new x / 32768 + old (1 - x / 32768)`, error 1.9e-6 on outputs up to 395 | VERIFIED |
| Taps | weight 0 follows `c[0x16]` only, 32768 follows `c[0x15]` only | VERIFIED |

One call a DSP pass is 21,701 calls a second, so the fade lasts 1093 calls = **50.4 ms**. [fx-delay-time](fx-delay-time.md) said 1085 calls and 45.2 ms (the step is truncated to 30, and the rate there assumed 48 kHz).

## 4. Port

`FirmwareFx::delay_time_fade` (`--fx-delay-time-fade`, off by default; `fx/fw_delay_fade.rs`): Digital mode (every unit since [fx-delay-pru](fx-delay-pru.md)). The default render is unchanged.

- A time change never reaches a fade in flight: the ARM writes at most one time every 250 ms and retries an early change 250 ms after it, on the organ unit too (D1431, [fx-delay-pru](fx-delay-pru.md) s5).
- ASSUMED: the engine's interpolated read stands in for the integer taps (`trunc(c) + 2`).

## 5. Factory programs

Organ delay (`python tools/fx_delay_census.py "<backup>.ns4b"`): of 384 programs, 2 have it on with the organ sounding in Scene I, both in Analog mode (their glide is `delay_analog_fw`); none in Digital. So **no factory program uses the organ fade** as stored; it is heard only when the delay is set to Digital and the time is turned or automated.

## Implications

- The delay leftovers are ported. What is left is an end to end null of the whole routine.

## Follow-ups

1. Done: 250 ms ([fx-delay-pru](fx-delay-pru.md) s5). Left: the retry period.
