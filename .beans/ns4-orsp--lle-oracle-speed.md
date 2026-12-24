---
# ns4-orsp
title: 'Run the LLE oracle faster (offline)'
status: in-progress
type: task
priority: normal
created_at: 2026-12-24T01:30:00Z
updated_at: 2026-12-24T02:40:00Z
parent: ns4-lle1
---

## Context
`lle_engine_run` is the audio oracle. It runs about 70 times slower than real time on a 4 vCPU
container (EMPIRICAL, one run, idle chips). Real time is not the goal here.

## Higher Goal
Shorter oracle runs with identical output.

## Acceptance Criteria
- [x] `--sharc-tier uop` starts with `--fx-routing firmware` (the tier wrapper forwards `set_unit_port`)
- [x] `--sharc-tier uop` translates only executed code (no `smc` on data tables), digest equal to `interp`
- [ ] Time and digest of the `interp`, `uop` and `sb` tiers measured on the same scenario
- [ ] The fastest tier with an identical digest is what the oracle tools use

## Out of Scope
Real time.

## Summary of Changes
- uop tier: on-demand code discovery. EMPIRICAL (OS v1.66, FX/PNO/ORG, 2400 ticks, fw routing, one note):
  `uop` 189.3 s to 2.83 s, `interp` 5.21 s, digest `e7c5fd4e4c23c65f` in all three.
