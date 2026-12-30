---
# ns4-sf01
title: 'Verify .nsmp4 Unison detune scale (map 0x50A/0x50C) on LLE and wire opt-in'
status: todo
type: task
priority: low
created_at: 2026-12-29T17:05:00Z
updated_at: 2026-12-29T17:05:00Z
---

## Context
Follow-up to `ns4-fg22` (PR #2016). The OS v1.66 ARM Unison voice builder (`0xC01E54BC..0xC01E595C`) reads `u16 BE` detune values from `\0map` `0x508..0x50F` into `[r4, #0x104..#0x120]`. Across the 195 factory `.nsmp4` files, `0x50A` is `15` in 186 files (`20/0/30` in 9) and `0x50C` is `40` in 182 files (`30/50/0/60` in 13), matching `DETUNE_2_CENTS = 0.573` and `DETUNE_3_CENTS = 1.525` in `synth/sample_unison.rs`.

## Higher Goal
Custom per-sample Unison 2/3 detunes match the hardware instead of using one fixed constant for all samples.

## Acceptance Criteria
- [ ] Run an LLE check on at least one factory sample with non-default `0x50A` or `0x50C` to confirm the exact conversion from raw units to cents
- [ ] Wire per-sample detune behind opt-in in `synth/sample_unison.rs` with unit tests and before/after numbers

## Out of Scope
Changing default non-`sample_unison_fw` playback; `\0map` `+0x7D0` (confirmed unread in `0xC01C0000..0xC01F5000`).

## Summary of Changes
None yet.
