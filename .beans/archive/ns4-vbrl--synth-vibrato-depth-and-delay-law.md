---
# ns4-vbrl
title: 'Synth vibrato: the firmware depth and delay laws'
status: completed
type: task
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
66 factory programs use synth vibrato. Depth and fade-in were fitted to one public video.

## Higher Goal
The native core plays vibrato the way the firmware does.

## Acceptance Criteria
- [x] Depth and delay laws recovered from the ARM and measured on the LLE
- [x] Ported behind a default-off switch with tests
- [x] Spec, research doc and audit row updated

## Out of Scope
Default flips; the rate law; sample-voice depth range; hardware comparison.

## Summary of Changes
`--synth-vibrato-law` (`synth/fw_vibrato.rs`), `tools/arm_vibrato.py`, `docs/research/synth-vibrato-law.md`.
