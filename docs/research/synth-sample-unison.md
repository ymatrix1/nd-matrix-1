# Unison on a sample layer: neighbour zones, width and level from the sample

- **Checked:** 2026-12-23
- **Sources (local, never committed):** the factory backup and its samples; the LLE (ARM and SY chip, OS v1.66) through `lle_engine_run`; `tools/sample_unison_check.py`. Derived values only (D20).
- **Question:** what does `Unison` 1 to 3 do on a `SAMPLES` layer? The native engine played detuned copies of one zone at the manual's cents (audit G04, bean `ns4-9z13`).

## 1. Short answer

The extra voices play **other zones of the same sample**, pitched to the same note. Which zones, how wide, the detune words (ASSUMED `raw * 25 * 100 / 65536` cents from `0x508`) and how loud the centre is are stored in the sample's `\0map` chunk.

| Setting | Voices | Pan (L, R) | Default detune, cents (`0, 15, 40`) |
|---|---|---|---|
| 1 | own zone, first neighbour | `(s, w)`, `(w, s)` | 0, 0 |
| 2 | the same | the same | `+0.5722`, `-0.5722` (former fixed `0.573`) |
| 3 | own zone, first, second neighbour | `(g, g)`, `(s, w)`, `(w, s)` | 0, `+1.5259`, `-1.5259` (former fixed `1.525`) |

`s = sqrt((1 + W) / 2)`, `w = sqrt((1 - W) / 2)`, `W` the sample's width at that setting (`0 .. 1`). Without Unison the voice has `(1, 1)`.

## 2. The fields

Offsets into the `\0map` chunk payload (version 21).

| Offset | Size | Meaning |
|---|---|---|
| `6 + 10 k + 6` | 4 | keys `a, b, c, d` for key `k` |
| `0x508` | 6 | three `u16 BE` detune words for settings 1, 2, 3 (`raw * 25 * 100 / 65536` cents; ASSUMED, manual ARM disassembly) |
| `0x510` | 3 | width in percent at settings 1, 2, 3 |
| `0x51D` | 3 | centre gain `g` at setting 3, `2^20` = 1.0 |

- **First neighbour:** the zone of key `c`, or of key `d` when `c` plays the note's own zone.
- **Second neighbour:** the zone of key `a`, or of key `b` when `a` plays the first neighbour's zone.
- The parser had read byte 6 of the entry (`a`) as the key's root note. Nothing plays from it.

Factory values:

| Field | Values seen |
|---|---|
| width `[1, 2, 3]` | `70 70 70` on most; also `60 70 80`, `80 50 50`, `80 70 70`, `70 70 80`, `70 80 90`, `70 80 100`, one sample `0 0 0` |
| centre gain | `0x0804DD` (-6 dB) on most; also `0x07259D` / `0x07259E` (-7), `0x065EA5` (-8), `0x05AD50` (-9) |

The bytes next to these (`02 02 03 02` after the widths, three more 3-byte gains around `0x51D`) were not seen to change anything measured.

## 3. Evidence

```bash
python3 tools/sample_unison_check.py target/sample_pitch/cases.jsonl target/lledir --slug SLUG
```

| Check | Result | Tag |
|---|---|---|
| zones, pan and detune of 3 samples (stereo, sparse mono, mono), settings 1 to 3, 15 keys each | 135 of 135 notes as predicted | VERIFIED |
| neighbour rule over every key from 36 to 96, setting 3 | 61 of 61 on 2 samples | VERIFIED |
| pan against the width byte, setting 1 | 81 factory samples, pairs `sqrt(.85, .15)`, `sqrt(.9, .1)`, `sqrt(.8, .2)`, `sqrt(.5, .5)` | VERIFIED |
| width per setting | 7 samples with different bytes | VERIFIED |
| detune matches `0, 15, 40` on the tested samples | 10 samples; the one of width 0 has none; non-default `0x508` words remain ASSUMED until an LLE check | VERIFIED for defaults; ASSUMED for custom `0x508` words |
| the same 3 samples held under Legato (up, down, past the ladder's ends, coarse `-7`) and Poly with coarse `+7` / `-5`: zones and pan of the slot's key, pitch of every voice | 81 of 81 as predicted (216 of 216 with the rows above) | VERIFIED |

Re-run 2026-12-26: `Acoustic Guitar` 33 of 33 as predicted. With the width 0 factory sample `Swing Big Band Soft Cls` bound as a stand-in, settings 1 to 3 give the same detune (none added), but under held Legato several zones differ from the prediction (for example 54 for a predicted 53 on 48 to 53); not traced.

The word the ARM sends for a voice's zone carries the detune (a smaller word plays higher). Some factory samples are off by a fixed amount without Unison (15.6 cents); the check takes that out.

## 4. What the engine does

With `--sample-unison-fw` (on top of the default firmware pitch; `synth/sample_unison.rs`, fields read by `cbin/sample_unison.rs`): the table of section 1, per voice its own zone, step and read position. A sample without the fields keeps the old copies, and so does the default engine.

| ASSUMED | Why |
|---|---|
| A slot change under Unison uses the ramp and the silent slot positions of a plain voice | measured on plain voices only ([synth-sample-slot-fade](synth-sample-slot-fade.md)) |
| A stereo zone takes the first word of the pan pair on its left channel | the pan word order is measured ([synth-sample-slot-fade](synth-sample-slot-fade.md)); stereo zones were not told apart |
| A Unison change while a note sounds falls back to the old copies for that note | not measured |

`--synth-unison-gain` still scales the voices. `--synth-unison-weights` does not touch sample layers, as before.

## Implications

- A sample with two or three zones per key range sounds chorused by timbre, not only by detune: copies of one zone cannot reproduce it.
- The parser's `key_map` is not a root table. Nothing used it for playback.

## Follow-ups

- FM Unison was already ported (`--synth-fm-unison`); it was not measured again here.
