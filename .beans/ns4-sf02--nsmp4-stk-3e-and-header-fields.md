---
# ns4-sf02
title: 'Check whether .nsmp4 \0stk +0x3E float or +0x09..+0x11 fields affect DSP playback'
status: todo
type: task
priority: low
created_at: 2026-12-29T17:05:00Z
updated_at: 2026-12-29T21:55:00Z
---

## Context
Follow-up to `ns4-fg24` (PR #2018). The OS v1.66 ARM `\0stk` v11 header parser (`0xC01D9284..0xC01D9494`) reads `+0x05..+0x37` into stroke descriptor `+0x18..+0x50` and stops before `0x38..EOF` (which holds both `+0x39` gain, used by playback, and `+0x3E` float).

## Higher Goal
Every non-constant field in `\0stk` is either traced to a DSP consumer or confirmed unused by playback.

## Acceptance Criteria
- [ ] Confirm via ARM trace or LLE whether `\0stk` `+0x3E` is read anywhere in sample playback (not ruled out by the header parser stopping at `+0x37`)
- [ ] Trace DSP consumers of `+0x09..+0x0F` (stored at stroke struct `+0x24..+0x2C`)
- [ ] Update `docs/specs/cbin-and-presets.md` section 5.3 with the findings

## Out of Scope
`meta` chunk and `\0sty` 4.2 extension (covered in PR #2018).

## Summary of Changes
ARM header parser byte map recorded (`0xC01D9284..0xC01D9494`, manual disassembly):
- `+0x05` (`u8`): `root_key` -> `[r6, #0x18]`
- `+0x06..+0x07` (`u16 BE`): `sample_rate` -> `[r6, #0x1C]`
- `+0x08` (`u8`): `channels` -> `[r6, #0x20]`
- `+0x09..+0x0B` (`u24 BE`): -> `[r6, #0x24]`
- `+0x0C` (`u8`): -> `[r6, #0x28]`
- `+0x0D..+0x0F` (`u24 BE`): -> `[r6, #0x2C]`
- `+0x10..+0x11` (`u16 BE`): discarded (`0xC01D9364`)
- `+0x12..+0x15` (`u32 BE`, `w1`): -> `[r6, #0x30]`
- `+0x1B..+0x1E` (`u32 BE`, `w2`): -> `[r6, #0x38]`
- `+0x24..+0x27` (`u32 BE`, `w3`): -> `[r6, #0x40]`
- `+0x28..+0x2A` (`u24 BE`): -> `[r6, #0x44]`
- `+0x2D..+0x30` (`u32 BE`, `w4`): -> `[r6, #0x48]`
- `+0x33..+0x36` (`u32 BE`, v11 only): -> `[r6, #0x4C]`
- `+0x37` (`u8`, v11 only): -> `[r6, #0x50]`
- `0x38..EOF` (including `+0x39` gain and `+0x3E` float): skipped by `0xC01D943C` in this parser; `+0x39` is read elsewhere, so `+0x3E` is not ruled out.
