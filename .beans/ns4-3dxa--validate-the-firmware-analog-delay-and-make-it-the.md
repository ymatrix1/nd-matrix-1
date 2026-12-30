---
# ns4-3dxa
title: Validate the firmware Analog delay against the LLE and make it the default
status: completed
type: task
created_at: 2026-12-30T00:00:00Z
updated_at: 2026-12-30T00:00:00Z
---

## Context
`--fx-delay-analog` was ported and opt-in (D1177); about 47 factory programs use the mode.

## Higher Goal
Default sound follows the firmware (D2026).

## Acceptance Criteria
- [x] Measured against the LLE (`tools/lle_delay_analog.py`).
- [x] Farthest programs explained; analog ping-pong fixed.
- [x] Default with opt-out; 384 program sweep.
- [ ] 17-clip guard (not run: no video in the session).

## Out of Scope
Delay feedback effects (`ns4-7wqd`), `delay_line`, `delay_bus_scale`.

## Summary of Changes
D2119.
