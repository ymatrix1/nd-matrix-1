---
# ns4-lbus
title: Firmware Leslie on the TO ROTARY bus (opt-in)
status: completed
type: task
priority: normal
created_at: 2026-12-23T06:00:00Z
updated_at: 2026-12-23T06:40:00Z
---

## Context
Piano and Synth layers routed `TO ROTARY` play through `rotary_bus`, which only ran the engine rotary model, never the firmware Leslie the organ can use.

## Higher Goal
Native core equal to the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] `--leslie-bus firmware` runs the firmware Leslie on the bus; default unchanged (D22)
- [x] Layer Init, Undo and Redo keep it; no allocation on the audio path
- [x] Affected factory programs counted
- [x] Before / after measured

## Out of Scope
- Making it the default; tracing the firmware feed of a piano or synth layer (OQ42)

## Summary of Changes
Switch, engine-owned third processor, `to_rotary_census`, tests, `docs/research/leslie-bus.md`. 2 of 384 factory programs are affected.
