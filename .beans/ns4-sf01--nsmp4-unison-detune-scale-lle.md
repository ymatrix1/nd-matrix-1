---
# ns4-sf01
title: 'Verify .nsmp4 Unison detune scale (map 0x50A/0x50C) on LLE and wire opt-in'
status: in-progress
type: task
priority: low
created_at: 2026-12-29T17:05:00Z
updated_at: 2026-12-29T21:56:00Z
---

## Context
Follow-up to `ns4-fg22` (PR #2016, merged). The OS v1.66 ARM Unison voice builder (`0xC01E54BC..0xC01E595C`) reads `u16 BE` detune values from `\0map` `0x508..0x50F` into `[r4, #0x104..#0x120]`. Across the 195 factory `.nsmp4` files, `0x50A` is `15` in 186 files (`20/0/30` in 9) and `0x50C` is `40` in 182 files (`30/50/0/60` in 13). Manual OS v1.66 ARM disassembly (`0xC01E219C..0xC01E21AC`) shows `raw * 25` (`add r0, r0, r0, lsl #2` twice) added to the pitch word (`1/65536` semitone, `0xC01E0BFC`), giving `raw * 2500 / 65536` cents. Defaults `0, 15, 40` give `0, 0.5722, 1.5259` cents.

## Higher Goal
Custom per-sample Unison 2/3 detunes match the hardware instead of using one fixed constant for all samples.

## Acceptance Criteria
- [x] Wire per-sample `0x508..0x50E` detune behind `--sample-unison-fw` with unit tests covering non-default words (`[0, 30, 60]`)
- [ ] Run a reproducible LLE check on at least one factory sample with non-default `0x50A` or `0x50C` to promote `ASSUMED` to `VERIFIED`

## Out of Scope
Changing default non-`sample_unison_fw` playback; `\0map` `+0x7D0` (confirmed unread in `0xC01C0000..0xC01F5000`).

## Summary of Changes
- Added `detune_raw: [u16; 3]`, `DEFAULT_DETUNE_RAW`, and `detune_cents` in `crates/nord-core/src/cbin/sample_unison.rs`.
- Wired `data.detune_cents(level)` in `crates/nord-core/src/synth/sample_unison.rs` with `custom_detune_words_scale_the_voice_ratios`.
- Updated `docs/specs/cbin-and-presets.md`, `docs/research/synth-sample-unison.md`, `docs/specs/synth-engine.md`, and `docs/OPEN-QUESTIONS.md` (OQ80).
