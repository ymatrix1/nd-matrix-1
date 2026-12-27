# The record words of a sample note: start, loop and loop decay

- **Checked:** 2026-12-23
- **Sources (local, never committed):** the factory backup and its samples; the LLE (ARM and SY chip, OS v1.66) through `lle_engine_run`, its `--rwatch` / `--wwatch` and `sharc-disasm` on the SY image; `tools/sample_loop_check.py`. Derived values only (D20).
- **Question:** what do the words `DM(0x9240A .. 0x92413)` of a `SAMPLES` voice carry, and does the engine loop as they say?

## 1. Short answer

They are the start, the loop start and the loop end of the stroke. The ARM sends a loop for **every** stroke. A stroke with a decay field `d > 0` loops too and fades: from the loop start on, the voice level is multiplied by `1 - d * 2^-23` once per SY control pass, 21,701.17 times a second (answered 2026-12-24, sections "Loop decay" and "The loop seam" below). The engine loops the decaying strokes too, with the decay and the seam (default since [D1769](../decisions/D1769-firmware-sample-pitch-and-loop-default.md)); `--legacy-sample-loop` loops only the strokes with `d = 0`.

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
- **Also under Fast Atk:** the ARM sends `DM(0x92439) = 1.0`, a 1 ms fade-in ([synth-sample-fast-fade](synth-sample-fast-fade.md)).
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
| `d > 0` | as the firmware (default since D1769; `--legacy-sample-loop`: plays to the end of the recording and stops) | loops `[w3, end)` with a decay |
| taps over the loop end | wrap (default since D1769; `--legacy-sample-loop`: read past the end of the recording) | the ring is continuous |
| Fast Atk, without `--sample-pitch fw` | starts 40 ms in | starts at `w2` |

On 103 factory samples, 808 strokes with `d > 0` have a loop; its level is above -50 dB of the stroke's peak on 713 of them.

## 6. Key release and cross-fade

Checked 2026-12-24.

```bash
python3 tools/sample_loop_check.py target/sample_pitch/cases.jsonl target/lledir --release 30
```

The same note (key 60, velocity 100, 6,000 ticks) is held and released at tick 2,600, with the sample bound. 30 single layer cases: 28 judged, 2 skipped (one plays no sample voice, on one the release is not seen).

| Result | Tag |
|---|---|
| 28 of 28: the SY is sent the same messages, in the same order, whether the key is released or not. 19 of them are looped strokes (`d = 0`), 9 carry a decay | VERIFIED (run) |
| At release, on PNO core 2 and ORG core 1 only the key words change: `DM(0xC1DCC..0xC1DCE)` (ORG core 1 in 2 cases). PNO core 1 takes further writes in 3 cases, programs named for an organ sound (6, 12 and 18 words; that they are the organ's release is inferred). The script compares every write in order and fails on a change anywhere else | VERIFIED (run, 2026-12-25) |

So release sends the SY no new loop or decay word. That the SY goes on looping and that the fade comes from the voice side is inferred from this, not observed: these runs end 3,400 ticks after the release and feed the ring with decoded PCM, which does not loop. The engine does what is inferred: its loop does not look at the gate, and the Amp envelope fades the voice.

**Release samples.** None: on the 195 factory samples the `\0map` records are exactly the strokes ([sample-pitch-census](sample-pitch-census.md) section 3), each a zone of keys.

**Cross-fade.** The note's words are a start, a loop start, a loop end, the start modulo 32 and the decay (section 2): none is a cross-fade length, and the engine uses none for `.nsmp4`. The chip adds none of its own either: see "The loop seam" below.

## Loop decay: reader, law and rate

Checked 2026-12-24. Runs: `cargo test --release -p nord-lle --test sy_sample_loop` (chain fed SY, the stroke of the factory program "Acoustic Guitar").

The run of section 4 fed the ring with decoded PCM, so the SY unpacker never ran. With the SY decoding its own chain stream ([golden-audio](golden-audio.md) s20) the word is read:

| Step | Observed | Tag |
|---|---|---|
| Latch | the unpacker meets the block with header bit 18 (the loop start) and stores `\|DM(0x92432)\|` in the voice's parameters (`pc 0x1C125E`); `1.0` until then | VERIFIED (run) |
| Consumer | the control-rate voice update (stores at `pc 0x1C06D7`) multiplies the voice level by that factor | VERIFIED (run): `level[n+1] / level[n]` equals the factor within `2e-7` |
| Rate | one store per SY audio interrupt of two frames: 21,701.17 per second, whatever the key | VERIFIED (run) for the count; key independence is a static reading |
| Audio | a stroke patched to `d = 1000` against `d = 0` (same ring data): the gain ratio changes by `-1.956` neper over 32,768 frames, the law gives `-1.954` | VERIFIED (run) |

So the level after `t` seconds in the loop is `(1 - d * 2^-23)^(21701.17 t)`, a time constant of about `386.5 / d` seconds (`d = 254`: 1.5 s).

## The loop seam

| Fact | Tag |
|---|---|
| The ring holds the recording up to the loop end and then the loop: no fade out, no fade in. The ring's one pole recursion keeps its state over the jump, so the first looped frame differs from the recording at the loop start by 7.1e-8 and the difference shrinks by `c0` (0.57) a frame | VERIFIED (run, `the_ring_runs_over_the_loop_end_without_a_cross_fade`, 2026-12-26) |
| The ring repeats with a period of exactly `end - start` frames (1,604) | VERIFIED (run, one stroke) |
| Every later block decodes to the loop again: one whole turn and 128 frames of the next, within `1e-8` of the recording fed through that recursion (the same test) | VERIFIED (run, 2026-12-26) |

`--sample-loop-fw` plays the loop as one periodic signal, so the 12 interpolation taps wrap with it. That the taps see the ring is the ordinary resampler path, not measured at the seam in the host audio.

Until 2026-12-25 the chain fed run turned to noise from the second loop block, and several strokes (mono ones too) left the reference decode. The cause was the emulator, not the firmware: `BITDEP` ORed over bits that `BFFWRP = 0` had left in the bit FIFO ([sharc-bitfifo](sharc-bitfifo.md) section 6). With that fixed, the horn, metallophone and upright bass strokes that diverged match the reference over the whole compared run.

## The Fast Atk word `DM(0x92439)`

It is a 1 ms fade-in with gain `1 - x^2`, which the ARM starts by writing `1.0` when Fast Atk moves a stroke's start ([synth-sample-fast-fade](synth-sample-fast-fade.md)). With the start kept at `w1` (style chunk `00 01`) the ARM does not write it, so `kSmpDynamic` 0 and 2 give the same ring and host audio; `1.0` written by a probe changes only the first 32 host frames (under 1 ms, gain 0.76).

## Implications

- The engine loops the `d > 0` strokes with the decay and wraps the taps (`synth/sample_loop.rs`), by default since [D1769](../decisions/D1769-firmware-sample-pitch-and-loop-default.md).
- The Fast Atk start is ported under `--sample-pitch fw`, also the default since D1769.
- Release needs no engine change (section 6).

## Follow-ups

- A hardware recording of a held one-shot as a check of the decay.
