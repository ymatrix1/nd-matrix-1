# The table builder `0xC01BE108`: index and gain laws (bean ns4-98f3, OQ21)

- **Checked:** 2026-12-26, OS v1.66.
- **Sources (local, never committed):** `bank0_CODE.bin`, capstone disassembly, `tools/arm_swept_bank_law.py verify` (unicorn), the ARM boot harness.
- **Question:** what index into the bank `0x2f730c` does the routine compute from its double constants, and what does it send?

## 1. Result

`VERIFIED`: a model of the laws below equals the ARM routine word for word over 700 random objects (537,600 words, 0 differ; `--seed 1 --cases 200` and `--seed 7 --cases 500`).

The routine reads a three point curve from its object. Each point has a frequency and two gains.

| Field | Point at step 40 | step 64 | step 88 |
|---|---|---|---|
| Frequency (Hz, `f32`) | `+0x180` | `+0x188` | `+0x190` |
| Gain `a` (dB) | `+0x198` | `+0x1A0` | `+0x1A8` |
| Gain `b` (dB) | `+0x1B0` | `+0x1B8` | `+0x1C0` |

`+0x1C8` selects the row set of the bank: `1` rows 0 to 5, `2` rows 12 to 17, any other value rows 6 to 11.

For each step `i` in 0..127:

| Quantity | Law |
|---|---|
| Log position of a frequency | `L(f) = ln(f / 65) / ln(8000 / 65)`, `0` for `f <= 0` |
| Bank position | `x = L(f64) + (i - 64) s`, with `s = (L(f64) - L(f40)) / 24` for `i < 64` and `(L(f88) - L(f64)) / 24` from 64 on |
| Row index | `127 x`, linear between entries, held at entry 0 below `x = 0` and at entry 127 above `x = 1` |
| Gain in dB | held at the step 40 value below 40 and at the step 88 value above 88, linear between the points |
| Linear gain | table `0x2f970c` (128 entries, `-20..20` dB, `10^(dB/20)` to 6.4e-8) at `127 (dB + 20) / 40`, clamped |

So the row index is a log frequency axis from 65 Hz to 8 kHz. The double constants are `24.0` (steps between points), `-20.0`, `20.0` and `40.0` (gain range).

## 2. What is sent

Six tables of 129 words per object, contiguous from DM `0xB1CCE + 0x306 k`, each to PNO core 2 and ORG cores 1 and 2 (record arrays `0xC054A468`, `0xC054A588`, `0xC054A228`, `0xC054A348`, `0xC054A6A8`, `0xC054A7C8`, read in the booted harness; `0x306 = 6 x 129`).

| Table | Offset | Word `i` |
|---|---:|---|
| 0 | 0 | short floats: gain `a` high half, gain `b` low half |
| 1 | 129 | short floats: row `B` high half, row `A` low half |
| 2 | 258 | row `C'` (`f32`) |
| 3 | 387 | row `C` |
| 4 | 516 | row `B'`, negated |
| 5 | 645 | row `A'`, negated |

Rows are numbered `A, B, A', B', C, C'` = 0 to 5 within a set. The model covers words 0 to 127; word 128 of each table is not written by the loop.

## Implications

- [fx-eq-words](fx-eq-words.md) s5 said two tables; there are six. The row at `0x2f970c`, read there as a Q curve, is the gain table.
- A port needs these laws plus the DSP stage that reads the tables.

## Follow-ups

1. The DSP stage that reads `0xB1CCE`: it gives the filter form and the role of the six rows (not derived here).
2. The caller (`0xC01EEBBC`) and what sets the three points.
