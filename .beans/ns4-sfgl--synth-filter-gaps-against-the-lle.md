---
# ns4-sfgl
title: Synth filter census gaps (cutoff, envelope amount, drive, LP+HP) against the LLE
status: in-progress
type: task
priority: high
created_at: 2026-12-31T21:00:00Z
updated_at: 2026-12-31T21:00:00Z
parent: ns4-lle1
---

## Context
`feature-gap-census.md` lists `synth.filter.cutoff`, `.env_amount`, `.drive` and `.lp_hp`. The earlier LLE sweeps behind them have no committed command.

## Higher Goal
The synth filter sounds like the firmware, and each default says why it is or is not the chip's.

## Acceptance Criteria
- [ ] A committed command compares every gap's default and switches with the LLE
- [ ] The factory programs that use a gap compared with the LLE, default and switches
- [ ] D2026 checked per gap; a flip only when every condition holds

## Out of Scope
Tuning to clips; GUI; the 17 clips (not on this machine).

## Summary of Changes
