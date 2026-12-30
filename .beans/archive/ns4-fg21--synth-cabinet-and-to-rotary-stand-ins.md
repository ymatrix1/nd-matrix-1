---
# ns4-fg21
title: 'Amp cabinet on synth layers and To Rotary on piano / synth are stand-ins'
status: completed
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T14:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): cabinet 7 programs, To Rotary 2.

## Higher Goal
These amp types sound as on the hardware.

## Acceptance Criteria
- [x] `synth_cab`, `leslie_bus`, `to_rotary_no_drive` compared and decided

## Out of Scope
Organ rotary.

## Summary of Changes
Compared and decided (pull request 1985, D1985): all three switches stay opt-in, no audio change.

| Switch | Blocks the default |
|---|---|
| `synth_cab` | ASSUMED `2F` to `F` step, EMPIRICAL port, no owner approval. 6 better / 1 worse against the LLE; the worse one is `Silent Upright` (source level error of the band pass, `synth-filter-2f`) |
| `leslie_bus` | no firmware or LLE reference for the piano / synth feed |
| `to_rotary_no_drive` | no firmware word; factory renders identical |
