---
# ns4-sfad
title: 'Sample octave slots: ramp and silent slot read as the SY chip does'
status: completed
type: task
created_at: 2026-12-29T21:00:00Z
updated_at: 2026-12-29T21:00:00Z
---

## Context
OQ80 left the fade shape, the read position after a change of slot and the pan word order ASSUMED.

## Higher Goal
`--sample-octave-slots-fw` changes slot as the firmware does.

## Acceptance Criteria
- [x] Measured on the LLE with a committed check
- [x] Ported with unit tests, still opt-in
- [ ] Default (needs the D22 guard on the owner's PC)

## Out of Scope
Default flips; `cbin` sample parsing (open PRs).

## Summary of Changes
`synth/sample_slot.rs`, `lle_engine_run --trace-sy-store-rows`, `tools/sample_slot_fade_check.py`, docs/research/synth-sample-slot-fade.md.
