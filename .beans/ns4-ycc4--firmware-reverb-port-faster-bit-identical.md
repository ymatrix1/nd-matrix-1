---
# ns4-ycc4
title: Firmware reverb port faster, bit-identical
status: in-progress
type: task
created_at: 2026-11-19T04:00:09Z
updated_at: 2026-12-26T12:00:00Z
---

## Context
The GUI Reverb checkbox (firmware reverb port) worsens crackle; the port costs about 1 ms per rack and 480 frame block.

## Higher Goal
GUI audio without block overruns with firmware FX (docs/research/gui-audio-glitches.md, TD-14).

## Acceptance Criteria
- [x] Output bit-identical (render_hash, goldens, pinned type/colour hashes)
- [x] Per type before/after table and profile in docs/research/fw-reverb-speed.md
- [ ] 2x on the reverb port (Spring 2.2x, multi-tap 1.5x, sum 1.7x against main of 2026-12-26)

## Out of Scope
Rack scheduling, idle skip, audio thread (gui-crackle session); release profile change (owner decision).

## Summary of Changes
E40 mul/add fast paths and inlining, paired window access, tests_fw_reverb_pinned.rs, fx_reverb_speed bench.

2026-12-26 sweep: left: the 2x target on the reverb port; [fw-reverb-speed](../docs/research/fw-reverb-speed.md) records about 1.3x, and the 2026-12-21 inlining gain is small. No 2x result is recorded.

2026-12-26 (W8): flat kernels for the Spring core and the multi-tap core, bit identical (generated ports kept as test references). Figures in [fw-reverb-speed](../docs/research/fw-reverb-speed.md). Multi-tap types stay under 2x: what is left is 40-bit arithmetic.
