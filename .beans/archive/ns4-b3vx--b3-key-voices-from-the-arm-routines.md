---
# ns4-b3vx
title: 'B3 stage: key voices from the ARM routines, opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context
The opt-in B3 stage replayed captured voice records and window words. The "per press voice slot jitter" of OQ18 was not decoded, so the stage was not bit equal.

## Higher Goal
The B3 key path writes what the instrument's ARM writes.

## Acceptance Criteria
- [x] Partial order, contact delays, percussion trigger and gate decoded
- [x] Python model equal to the ARM, percussion off, 2nd and 3rd harmonic
- [x] Rust port behind `--b3-voice-alloc on`, tables read from the user's OS file (v1.66, v1.68)
- [x] Default audio unchanged

## Out of Scope
Tonewheel leakage on the B3, sample check of the stage output, default change.

## Summary of Changes
`organ/b3_key_alloc.rs`, shared `b3_voice_pool.rs`, the flag, `tools/organ_b3_alloc.py`, `tools/arm_b3_alloc_oracle.py`, research `organ-b3-voice-alloc.md`.
