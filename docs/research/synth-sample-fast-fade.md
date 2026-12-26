# The fade-in of a Fast Atk sample note

- **Checked:** 2026-12-24
- **Sources (local, never committed):** the factory backup and its samples; the LLE (ARM and SY chip, OS v1.66) through `lle_engine_run`; `sharc-disasm` on the SY image; `tools/sample_fade_check.py`. Derived values only (D20).
- **Question:** what does the word `DM(0x92439) = 1.0` that the ARM sends under Fast Atk do?

## 1. Short answer

It is a 1 ms fade-in. A note that starts inside the recording fades in with gain `1 - x^2`, `x` going from 1 to 0 in 21.7 SY interrupts. `--sample-pitch fw`, which already starts such a note at `w2`, now does the fade too.

## 2. The word

| Step | Tag |
|---|---|
| A voice start sets `DM(0x92439 + 0x38 k)` to `0x3D3CBACC` (about 1/21.7) | VERIFIED (run, SY `0x1C07A9`) |
| Under `kSmpDynamic` 2 and 3, on a sample whose `\0sty` chunk does not begin `00 01`, the ARM writes `1.0` over it | VERIFIED (run) |
| The playing routine (`0x1C10EE`) computes `x = max(word - 0x3D3CBACC, 0)`, multiplies the voice gain of both frames of the interrupt by `1 - x^2`, and stores `max(x, 0x3D3CBACC)` | VERIFIED (listing; the stored words are those of the run) |

So `x_n = max(1 - n k, 0)` at the `n`-th interrupt, `k = 0x3D3CBACC`, and an interrupt is two frames at 43,402.34375 Hz. With the word left on its floor, `x = 0` and the gain is 1.

## 3. Evidence

```bash
python3 tools/sample_fade_check.py target/sample_pitch/cases.jsonl target/lledir --slug Bank_A__String_Quintet
```

| Program | `kSmpDynamic` 0, 1 | `kSmpDynamic` 2, 3 | Tag |
|---|---|---|---|
| String Quintet, Solo Flute (the sample moves its start) | word on the floor | `1 - n k` at 6 and 20 interrupts, on the floor at 40 | VERIFIED |
| Acoustic Guitar (the sample keeps its start) | word on the floor | word on the floor | VERIFIED |

On the 7,418 strokes of the factory bank `w2` is after `w1`, so a sample that does not carry `00 01` always moves its start.

## 4. The engine

`synth/sample_fade_in.rs`, under `--sample-pitch fw`: a new note under Fast Atk on a zone whose start moved fades in by the rule above, spread over the engine's frames. A Mono / Legato voice that changes zone does not fade in again (ASSUMED: not measured).

On three factory programs that use Fast Atk (Heart Strings II, Arctic Choir Whl, Breath Pad; key 60, velocity 100, `lle_census_native --sample-pitch fw`, wet renders) the largest difference the fade makes is -73 dBFS (EMPIRICAL, engine renders).

## Implications

- The default does not change.
- The record word `0x92439` is decoded.

## Follow-ups

- What a Mono / Legato zone change writes to the word.
