# Remaining `\0sty` bytes in ARM OS v1.66 (`+3`, `+7`, `+95`, `+98`)

- **Checked:** 2026-12-30
- **Sources:** OS v1.66 (`bank0_CODE.bin`, `bank0_SRAM.bin`, local only); Factory Restore RevK v1.66 (`.reference/`, 92-byte `Carina Accordion 1_PS 4.1.nsmp4` and 108-byte `Spitfire String Quintet 4.2.nsmp4`); `tools/arm_sty_remaining.py`; [data/sty-remaining-check.csv](data/sty-remaining-check.csv); [sample-style-chunk.md](sample-style-chunk.md); [sample-string-release.md](sample-string-release.md).
- **Question:** Does the ARM sample-apply routine `0xC01C1ACC(layer + 0x238, object + 0xFC)`, `bind_layer`, or any sender in `sty_send_map.SENDERS` read the remaining `\0sty` bytes `+3` (`AMP_VELOCITY`), `+7` (`VIBRATO_RATE`), `+95` (`EXT_FLAG`), and `+98` (`EXT_RELEASE`)?

Only derived numbers and flags are recorded; no firmware bytes or disassembly are committed (D20/D128). `crates/nord-core/src/cbin/sample_style.rs` was intentionally not modified.

## Summary

| `\0sty` byte | Struct offset | Object offset | Read by `0xC01C1ACC` | Read by `bind_layer` / senders | Result |
|---|---|---|---|---|---|
| `+3` (`AMP_VELOCITY`) | `+0x64` | `+0x160` | No (0) | No (0) | Not read in this routine; 0 block diffs for values `0`, `3`. |
| `+7` (`VIBRATO_RATE`) | `+0x74` | `+0x170` | No (0) | No (0) | Not read in this routine; 0 block diffs for values `0`, `127`. |
| `+95` (`EXT_FLAG`) | `+0x155` | `+0x251` | Yes (1) | No (0) | **Divergence vs `sample_style.rs`:** parser sets `+0x155 = 1` iff **`+94 != 0` and `+95 == 1`**. Clearing `+0x155` gives 7 diffs (`block +0x224` unwritten, `0x22C..0x254` set to `0xC0000000`). |
| `+98` (`EXT_RELEASE`) | `+0x170` | `+0x26C` | No (0) directly | No (0) | **Confirmed via parser copy:** when active, parser copies `[+98, +101, +104]` (`[53, 49, 43]`) over `+0x128..+0x130` (`+79..+81`), and `0xC01C1ACC` reads `+0x128` (`0xF5000000` = `(53 - 64) << 24`). |

## Method

`tools/arm_sty_remaining.py` loads each factory sample through `arm_sample_probe.load_sample`, hooks memory reads of the parsed `0x17C`-byte struct (`object + 0xFC`) during:

1. `arm_sample_probe.bind_layer(emu, 0)` and the eight senders in `sty_send_map.SENDERS`.
2. `0xC01C1ACC(layer + 0x238, object + 0xFC)`, probing single-field overrides and counting written word diffs in `layer + 0x238`.
3. Parser gating on `Spitfire String Quintet 4.2.nsmp4` across `(+94, +95)` in `(1, 1), (1, 0), (1, 2), (1, 255), (0, 1)`.

## Findings

### `+3` (`AMP_VELOCITY`) and `+7` (`VIBRATO_RATE`)

- On both the 92-byte sample (`Carina Accordion 1`) and the 108-byte sample (`Spitfire String Quintet`), neither `struct +0x64` (`object +0x160`) nor `struct +0x74` (`object +0x170`) is read by `0xC01C1ACC`, `bind_layer`, or any of the eight senders.
- Overriding them produces 0 diffs in `layer + 0x238`.
- **Limit:** this rules out `0xC01C1ACC` and the eight senders only; a separate sample-preset-apply path (not traced here) could still read `object +0x160` and `object +0x170`. The empirical laws in `sample_style.rs` (83.6 % and 94.8 % factory match) remain neither confirmed nor refuted by this trace.

### `+95` (`EXT_FLAG`) and `+98` (`EXT_RELEASE`)

| `+94` | `+95` | `struct +0x155` | `struct +0x128` (`+79` slot) | `struct +0x170` (`+98` slot) |
|---|---|---|---|---|
| 1 | 1 | `1` | `53` (`+98`) | `53` |
| 1 | 0 | `0` | `49` (`+79`) | `53` |
| 1 | 2 | `0` | `49` (`+79`) | `53` |
| 1 | 255 | `0` | `49` (`+79`) | `53` |
| 0 | 1 | `0` | `49` (`+79`) | `0` |

- `struct +0x155` is byte 1 of word `struct +0x154` (bytes 2..3 carry unrelated values; byte 0 is `sty +90`).
- **Divergence:** `sample_style.rs` currently checks `payload.len() > EXT_RELEASE && payload[EXT_FLAG] == 1` without checking `payload[94] != 0`. In the firmware parser, `(+94 = 0, +95 = 1)` disables the extension (`+0x155 = 0`, `+0x170 = 0`, and `+0x128` stays `49`). This matches the rule already documented in [sample-string-release.md](sample-string-release.md).
- **Release curve:** `+98` is the low-key value of `[+98, +101, +104]`, not a standalone scalar. On `Spitfire String Quintet`, `0xC01C1ACC` writes `block +0x1F4 = 0xF5000000` (`(53 - 64) << 24`) from `struct +0x128` (overwritten by `+98`), matching the baseline of `79=100` in [data/sty-remaining-check.csv](data/sty-remaining-check.csv).
- On the 92-byte sample (`Carina Accordion 1`, `+79 = 23`), `block +0x1F4` baseline is `0xD7000000` (`(23 - 64) << 24`), shifting to `0x24000000` (`(100 - 64) << 24`) when `struct +0x128 = 100`.
- When only byte `struct +0x155` is cleared (`95=0`, leaving `struct +0x154` and bytes `+0x156..+0x157` untouched), `0xC01C1ACC` shows 7 diffs: `block +0x224` is not written and `block +0x22C..0x254` all become `0xC0000000` (`-64 << 24`, no drop).
- In the `parser_gate` runs (which call `bind_layer`, `SENDERS`, and `0xC01C1ACC` on each loaded sample and compare written block words against `(1, 1)`), every disabled case (`(1, 0)`, `(1, 2)`, `(1, 255)`, `(0, 1)`) shows 10 block-word diffs versus `(1, 1)`, while `(1, 1)` against itself shows 0.

## Implications

- `crates/nord-core/src/cbin/sample_style.rs` and `tools/sample_style_decode.py` should require `payload[94] != 0 && payload[95] == 1` for the 108-byte extension, and `docs/specs/cbin-and-presets.md` should record the same gate (tracked separately in the parser-fix PR).
- Because `0xC01C1ACC`, `bind_layer`, and the eight senders in `sty_send_map.SENDERS` do not read `struct +0x64` (`+3`) or `struct +0x74` (`+7`), those bytes remain empirical until their actual consumer path is traced.

## Follow-ups

- Update `sample_style.rs`, `tools/sample_style_decode.py`, and `docs/specs/cbin-and-presets.md` to check `payload[94] != 0` alongside `payload[95] == 1`.
- Trace the sample-preset-apply path outside `0xC01C1ACC` and `sty_send_map.SENDERS` to check whether it reads `object +0x160` (`+3`) or `object +0x170` (`+7`).
- Optionally record `struct +0x12C` (`+101`) and `struct +0x130` (`+104`) directly in the `parser_gate` CSV note alongside `+0x128`.
