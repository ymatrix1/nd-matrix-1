---
# ns4-sfgl
title: Synth filter census gaps (cutoff, envelope amount, drive, LP+HP) against the LLE
status: completed
type: task
priority: high
created_at: 2026-12-31T21:00:00Z
updated_at: 2027-01-01T00:00:00Z
parent: ns4-lle1
---

## Context
`feature-gap-census.md` lists `synth.filter.cutoff`, `.env_amount`, `.drive` and `.lp_hp`. The earlier LLE sweeps behind them have no committed command.

## Higher Goal
The synth filter sounds like the firmware, and each default says why it is or is not the chip's.

## Acceptance Criteria
- [x] A committed command compares every gap's default and switches with the LLE
- [x] The factory programs that use a gap compared with the LLE, default and switches
- [x] D2026 checked per gap; a flip only when every condition holds

## Out of Scope
Tuning to clips; GUI; the 17 clips (not on this machine).

## Summary of Changes

[synth-filter-gaps](../docs/research/synth-filter-gaps.md): `tools/synth_filter_lle_check.py`, two data files. No default changed: `cutoff` and `env_amount` fail D2026 condition 5 (and the cutoff factor is vetoed, D1467); `drive` and `lp_hp` are already the default with opt-outs. Not done: the Drive stage's oversampling, `Flautando Pad` and the legacy drive programs that are closer, the 17 clips (the other further programs of `--synth-fw-cutoff` are explained in synth-fw-cutoff s6.1).
