---
# ns4-r8pn
title: 'Aux KB notes give the piano the internal velocity r8'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context

`--firmware-velocity-curves` gave the piano the velocity nearest to an Aux note's `r8` (system-velocity-curves follow-up).

## Higher Goal

The Aux KB curves as the voice init of the firmware plays them.

## Acceptance Criteria

- [x] Touch tables read from the OS update file (v1.66 and v1.68)
- [x] Unit tests; default render bit-identical

## Out of Scope

Synth, sounds without a level model, the Clavinet D6 gate at `r8 <= 15`, defaults.

## Summary of Changes

`engine/fw_touch_positions.rs`; `TouchCurve::At`; `PianoLayer` per-note positions; D1416.
