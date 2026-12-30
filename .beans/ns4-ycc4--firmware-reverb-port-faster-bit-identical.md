---
# ns4-ycc4
title: Firmware reverb port faster, bit-identical
status: in-progress
type: task
created_at: 2026-11-19T04:00:09Z
updated_at: 2026-12-29T01:00:00Z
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

2026-12-26 (atf2 session): not attempted further, to leave the kernels to the open pull request 1722 (W23). `fx_reverb_speed` sum on one 4 vCPU host, min of 3, all hashes equal: main 3.32 ms per 480 frame block, with 1722 3.12 ms (1.06x). What is left is 40-bit arithmetic (`fw_ext40.rs`) or the release profile (owner decision), see [fw-reverb-speed](../docs/research/fw-reverb-speed.md). D1725 (pull request 1725) runs the synth layers' reverb core twice as often, so the target matters more once it merges.

## Triage 2026-12-29

State at main `48c07c6b`: partial. 2x speed target not met.
