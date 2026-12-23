---
# ns4-pw1d
title: 'Synth: verify tune, PURE and SYNC pulse scales against the firmware'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
parent: ns4-lle1
---

## Context
The feature gap census listed fine / coarse tune, PURE pulse, PURE sine / triangle and SYNC pulse 33 / 10 as ASSUMED.

## Higher Goal
Native core equal to the firmware, with the ARM and SHARC harnesses as oracle.

## Acceptance Criteria
- [x] Each scale checked in the ARM harness or SHARC oracle, recorded in `docs/research/synth-pure-waves.md`
- [x] Firmware law ported behind a switch, unit tests and provenance tags
- [x] Spec, audit and decision D1304 updated

## Out of Scope
Level rows, SHAPE saw, SAMPLES, hardware recordings.

## Summary of Changes
`synth/fw_pure.rs` (opt-in `--synth-pure-waves`; default flip waits for the D22 clips), `tools/synth_tune_law.py`, `tools/synth_stage_golden12.py`; tune law unchanged and tagged VERIFIED.
