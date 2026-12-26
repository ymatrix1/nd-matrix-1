---
# ns4-slp1
title: 'SAMPLES loop as the SY plays it: decay and seam'
status: completed
type: task
priority: normal
created_at: 2026-12-24T19:00:00Z
updated_at: 2026-12-24T19:00:00Z
---

## Context
OQ96: the rate of the loop decay field of a sample stroke was open, and whether a loop without cross-fade matches the chip was not checked.

## Higher Goal
The native core does what the firmware does.

## Acceptance Criteria
- [x] Reader of the decay word found, law and rate measured on the LLE
- [x] Loop end compared on the chip's ring: no cross-fade
- [x] Ported behind `--sample-loop-fw`, default unchanged
- [x] Reproducible check `crates/nord-lle/tests/sy_sample_loop.rs`
- [x] Ring from the second loop block on: the noise was the emulator's `BITDEP` over old FIFO bits; fixed, the ring follows the loop

## Out of Scope
Default flip, sample pitch (PR 1467), release of a faded voice.

## Summary of Changes
Parser keeps the loop of strokes with a decay field, `synth/sample_loop.rs` plays it, spec, research note, OQ96 closed.
