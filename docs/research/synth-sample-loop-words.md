# The record words of a sample note: start, loop and loop decay

- **Checked:** 2026-12-23
- **Sources (local, never committed):** the factory backup and its samples; the LLE (ARM and SY chip, OS v1.66) through `lle_engine_run`, its `--rwatch` / `--wwatch` and `sharc-disasm` on the SY image; `tools/sample_loop_check.py`. Derived values only (D20).
- **Question:** what do the words `DM(0x9240A .. 0x92413)` of a `SAMPLES` voice carry, and does the engine loop as they say?

## 1. Short answer

They are the start, the loop start and the loop end of the stroke. The ARM sends a loop for **every** stroke. The engine loops only strokes whose decay field is 0. For the others the ARM also sends a decay coefficient; how fast it acts is **open** (OQ96), so nothing is ported.

## 2. The words

A position is `page * 0x3FE0 + offset`, in 32-bit words of the sample. `next(x) = (x / 32 + 1) * 32`.

| Word | Value |
|---|---|
| `0x9240A`, `0x9240B` | start: `next(w1)`, as `(page, offset)` |
| `0x9240C`, `0x9240D` | loop start: `next(w3)` |
| `0x9240E`, `0x9240F` | loop end: loop start plus the words from `w3` to the end of the stream |
| `0x92410 .. 0x92412` | not sent for a sample voice |
| `0x92413` | start field `mod 32` |
| `0x92432` | `-(1 - d * 2^-23)` |

Stroke header (`\0stk` payload): `w1` at `+0x12`, `w2` at `+0x1B`, `w3` at `+0x24` (`u32`), `d` at `+0x29` (`u16`). Voices repeat the block every `0x38` words.

- **Loop.** `[w3, end of stream)` is the loop the engine already plays for `d = 0`. A stroke with `w3` at the end of its stream sends an empty loop.
- **Decay.** `d` is 0 on the looped strokes and 22 to 684 on the others seen (25 values, the coefficient exact for each). The parser reads `d` only as "no loop".
- **Fast Atk** (`kSmpDynamic` bit 1). The start field is `w2` instead of `w1`; the loop does not move. A sample whose `\0sty` chunk begins `00 01` keeps `w1`. No Dyn alone (value 1) changes none of these words. This answers the attack start part of OQ78. With `--sample-pitch fw` the engine starts there (`synth/sample_dyn.rs`); without it, at a fixed 40 ms (ASSUMED). On the 3,852 strokes of the 103 samples `w2` is a frame boundary, and the frame there has LPC order 0, so decoding can start on it.
- **Also under Fast Atk:** the ARM sends `DM(0x92439) = 1.0`, and the playing routine reads it. What it does is not decoded and not ported.
- **No Dyn.** At `kSmpDynamic` 0 to 3 no sample voice word changes with the velocity (30 and 127, amp and filter velocity on): only the key words `DM(0xC1DCC)` and `DM(0xC1DCD)` differ. So these words do not show what No Dyn does. The DSP state does: see [sample-style-chunk](sample-style-chunk.md), "The DSP reader of the No Dyn word".

## 3. Evidence

```bash
python3 tools/sample_loop_check.py target/sample_pitch/cases.jsonl target/lledir
python3 tools/sample_loop_check.py target/sample_pitch/cases.jsonl target/lledir --strokes
python3 tools/sample_loop_check.py target/sample_pitch/cases.jsonl target/lledir --velocity 6
```

| Check | Result | Tag |
|---|---|---|
| the table of section 2 on 201 cases at key 60; 41 single layer cases with `kSmpDynamic` 0 and 2, the others as stored | 233 of 233 notes as predicted, 9 skipped (no single set of words) | VERIFIED |
| Fast Atk and the `\0sty` flag, single layer programs | 39 of 39 | VERIFIED |
| `--strokes`: the frame at `w2` on the 103 factory samples | 3,852 of 3,852 strokes start a frame there, of LPC order 0 | VERIFIED |
| `--velocity 6`: words sent at velocity 30 and 127, `kSmpDynamic` 0 to 3, amp velocity 3, filter velocity on, 6 single layer programs | only `0xC1DCC` / `0xC1DCD` differ (one program: nothing) | VERIFIED |
| the same start whatever the program: two samples swapped between two programs | the start follows the sample | VERIFIED, one pair |

That the SY reads these pairs and repeats the loop is from [golden-audio](golden-audio.md) s19 (not run again here).

## 4. What the LLE does with the decay word

| Observation | Tag |
|---|---|
| The only load of `DM(0x92432)`, up to 60,000 ticks, is at `pc 0x1C077D`, a paired (SIMD) load into the second processing element, before the call of the voice's state routine | VERIFIED (run) |
| The routine of a playing voice (`0x1C10EE`) writes that register before reading it | EMPIRICAL (listing) |
| A held note of a stroke with `d = 684` keeps the same level from 0.9 s to 4 s, past its loop start | VERIFIED (run); LLE audio is not an oracle of level here |

So the LLE cannot time the decay. `d * 2^-23` per SY frame would give a time constant of `193 / d` seconds, per two frames `386 / d`; neither is measured.

## 5. Differences from the engine

| Case | Engine | Firmware |
|---|---|---|
| `d > 0` | plays to the end of the recording and stops | loops `[w3, end)` with a decay |
| Fast Atk, without `--sample-pitch fw` | starts 40 ms in | starts at `w2` |

On 103 factory samples, 808 strokes with `d > 0` have a loop; its level is above -50 dB of the stroke's peak on 713 of them.

## Implications

- Looping the `d > 0` strokes without the decay would hold notes that should fade. Not ported.
- The Fast Atk start is ported under `--sample-pitch fw`.

## Follow-ups

- OQ96: the rate of the decay coefficient (a hardware recording of a held one-shot, or the SY code that consumes it).
- Decode `DM(0x92439)`.
