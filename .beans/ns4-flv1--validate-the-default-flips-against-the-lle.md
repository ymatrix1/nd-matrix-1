---
# ns4-flv1
title: Validate the default flips against the LLE
status: in-progress
type: task
created_at: 2026-12-24T17:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
The owner asked whether the "verified" flips really agree with the LLE.

## Higher Goal
A flip that makes the native core differ more from the LLE is found before the owner hears it.

## Acceptance Criteria
- [x] 384 programs: one LLE reference, `--legacy-all`, batch 1 off, `main`, batch 2, `--synth-fw-cutoff`
- [x] Regressions attributed one opt-out at a time; unjudged programs listed apart
- [x] `tools/lle_flip_compare.py` with tests; report and data
- [x] Owner decides on `synth-filter-law` (held, D1467)
- [ ] Owner decides on the Osc Ctrl pair and the settled rates
- [ ] LLE pitch defect of pull request 1511 (needs that program file)

## Out of Scope
Changing a constant or a default.

## Summary of Changes
`docs/research/flip-validation-vs-lle.md`, its CSV, `tools/lle_flip_compare.py`. The A35 / A36 note was redone with committed commands after review.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner.** Owner decides on the Osc Ctrl pair and settled rates; the PR 1511 pitch defect needs that forum program file.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Osc Ctrl pair and settled rates (#1949 covers only the rates); #1511 needs the program file.
