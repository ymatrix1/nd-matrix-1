---
# ns4-3dxa
title: Validate the firmware Analog delay against the LLE
status: completed
type: task
created_at: 2026-12-30T00:00:00Z
updated_at: 2026-12-30T00:00:00Z
---

## Context
`--fx-delay-analog` was ported and opt-in (D1177); about 47 factory programs use the mode.

## Higher Goal
Default sound follows the firmware where D2026 allows it.

## Acceptance Criteria
- [x] Measured against the LLE (`tools/lle_delay_analog.py`).
- [x] Farthest programs explained; analog ping-pong fixed with a test.
- [x] Default decided by D2026: stays opt-in (D2119).

## Out of Scope
Delay feedback effects (`ns4-7wqd`), `delay_line`, `delay_bus_scale`, the 17-clip guard.

## Summary of Changes
D2119.
