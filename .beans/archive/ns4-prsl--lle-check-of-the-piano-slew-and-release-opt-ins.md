---
# ns4-prsl
title: 'LLE check of the piano slew and release opt-ins'
status: completed
type: task
priority: normal
created_at: 2026-12-31T00:00:00Z
updated_at: 2027-01-01T00:00:00Z
---

## Context

Rows 1 and 2 of docs/research/feature-gap-census.md (`piano.level_slew`, `piano.release`, 272 factory programs each) are opt-ins: `--piano-slew-fw`, `--firmware-piano-release-time`, `--firmware-piano-shaped-release`.

## Higher Goal

The default follows the firmware where D2026 holds.

## Acceptance Criteria

- [x] LLE numbers before and after for each of the three switches, from a committed check
- [x] VERIFIED status of algorithm and mapping stated per switch
- [x] render_hash, 384 program sweep, programs that get worse listed, explained where the cause is known
- [x] Each switch flipped with a legacy opt-out, or kept opt-in with the failing condition named

## Out of Scope

GUI changes, hardware recordings, tuning constants to clips.

## Summary of Changes

All three stay opt-in (docs/research/piano-release-slew-lle.md). New opt-in `--firmware-piano-keyup-rate`: the key-up voice decays by its stroke's rate word, VERIFIED on the ARM. `tools/lle_piano_release.py` measures the slew and the rate too and takes `--ablate`.
