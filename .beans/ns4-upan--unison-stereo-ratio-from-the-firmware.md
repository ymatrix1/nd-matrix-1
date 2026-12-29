---
# ns4-upan
title: 'Unison stereo ratio from the firmware'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
The engine panned a Unison voice with 0.43 in its weaker channel, fitted from a video. The ARM writes cos and sin of pi/8.

## Higher Goal
Default behaviour follows the firmware where it can be read.

## Acceptance Criteria
- [x] The ratio measured on a full-machine run per oscillator type
- [x] A test compares the engine with those readings and fails on 0.43
- [x] 384 program sweep before and after, opt-out, decision
- [ ] D22 clip guard (the clips are on the owner's computer)

## Out of Scope
Unison on SUPER and MULTI (already ported: stage Unison, D1666), Samples and the FM copies.

## Summary of Changes
`UNISON_FW_WEAK_CHANNEL_GAIN` on the firmware-weights path; `tools/synth_unison_pan_lle.py`; `docs/research/synth-unison-pan-lle.md`.
