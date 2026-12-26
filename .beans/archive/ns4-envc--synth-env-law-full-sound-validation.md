---
# ns4-envc
title: 'Synth env law: explain the programs it makes worse against the LLE'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
The full-sound census switch sweep (PR 1306) gave `--synth-fw-env-law` the best balance, with some programs worse.

## Higher Goal
The native synth matches the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] Reproduce on current `main` against the LLE.
- [x] Explain the programs that get worse, against the firmware.
- [x] Say whether the switch is a default candidate.
- [x] ADR law and settled rates: why the balance is zero.

## Out of Scope
Filter cutoff (PR 1296), LFO (PRs 1286, 1291), default flips.

## Summary of Changes
`tools/synth_env_law_census.py`, research note `synth-env-law-census.md` with data, spec s4.7 note, decision record. No engine change: the port matches the oracle; the fitted cutoff factors cause most regressions.
