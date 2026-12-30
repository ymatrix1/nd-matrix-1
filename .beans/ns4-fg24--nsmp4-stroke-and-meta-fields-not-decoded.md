---
# ns4-fg24
title: '`.nsmp4` stroke record, `meta` chunk and extension fields are not decoded'
status: in-progress
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T18:35:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): `stk` +0x09..0x11, +0x2D, +0x3E (51 sounds off default), the `meta` chunk and the 4.2 `sty` extension.

## Higher Goal
Every stored field has a known meaning.

## Acceptance Criteria
- [ ] Each field traced to a firmware reader, or recorded as unused

## Out of Scope
Sty EQ and velocity fields.

## Summary of Changes
- Recorded OS v1.66 ARM findings in `docs/specs/cbin-and-presets.md` section 5.3 and added `tools/nsmp4_field_audit.py` + `tools/tests/test_nsmp4_field_audit.py`:
  - `meta` chunk (`atem`, version 1, 12 bytes): `bank0_CODE.bin` has 61 4-byte-aligned `atem` hits, all below `0xC00A0000` (0 hits at or above `0xC00A0000`), including `atem` + version 1 at `0xC0016560`; whether the sample audio loader reads it via a table lookup is unknown (`EMPIRICAL`).
  - `\0stk` v11 reader (`0xC01D9284..0xC01D9494`): reads `+0x05..+0x37` into stroke descriptor `+0x18..+0x50` (`+0x10..+0x11`, `+0x16..+0x1A`, `+0x1F..+0x23`, `+0x2B..+0x2C`, `+0x31..+0x32` discarded; v11 reads `+0x33..+0x36` -> `+0x4C` and `+0x37` -> `+0x50`). Does not read `+0x39` gain or `+0x3E` (`f32 BE`, 20.0 in 5442 of 7418 factory strokes, 0.0 in 32, `0.380915..13.880469` in 1944 strokes across 51 files: 16 `Bass`, 2 `Choir`, 17 `Guitar_Plucked`, 16 `Percussion Tuned`; `EMPIRICAL`).
  - `\0sty` 4.2 extension (`+92..+107`, 16 bytes): across all 23 108-byte factory files, only two tails appear (16 zero except `+94 == 1`, 7 String Quintet handled by `sample_string_release.rs`); bytes `+92`, `+93` and `+105..+107` are zero in all 23 files and remain unused/untraced (`EMPIRICAL`).

## Triage 2026-12-29

In progress: factory census counts and the `atem` hit scan are checked by `tools/nsmp4_field_audit.py`. The `\0stk` loader byte map is from manual OS v1.66 ARM disassembly (`0xC01D9284..0xC01D9494`, no committed check yet). Kept open because consumers of `\0stk` descriptor fields `+0x24/+0x28/+0x2C/+0x48/+0x4C`, the reader of `+0x3E`, whether `meta` is read via a table, and `OQ77` bytes `+92`, `+93`, `+105..+107` are not yet traced.
