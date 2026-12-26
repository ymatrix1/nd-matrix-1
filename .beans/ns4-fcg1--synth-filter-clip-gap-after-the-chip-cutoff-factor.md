---
# ns4-fcg1
title: 'Synth filter: hardware clip gap with the chip cutoff factor'
status: in-progress
type: task
priority: high
created_at: 2026-12-24T03:00:00Z
updated_at: 2026-12-26T03:00:00Z
---

## Context
The chip applies a cutoff factor of 1.0 (LLE). Flip batch 2 left it opt-in (`--synth-filter-law 1.0`) by the owner's decision of 2026-12-24. On the 12 committed hardware clips the fitted factors score 2.18 and one factor of 1.015 scores 3.36 (D121, lower is better). The gap is not explained.

## Higher Goal
The native core matches the firmware and the instrument at the same time.

## Acceptance Criteria
- [ ] Run the 17 clips on the owner's computer with and without `--synth-filter-law 1.0`
- [ ] Find which clips carry the gap and why (cutoff, envelope, oscillator level or Ladder24 level against resonance)
- [ ] Port what the firmware does that explains it, or record why the clips differ from the chip

## Out of Scope
Fitting new per type factors.

## Summary of Changes
None yet.

2026-12-26 sweep: left: all three boxes. [flip-batch-2-clips-vs-lle](../docs/research/flip-batch-2-clips-vs-lle.md) compared seven of the programs with the LLE only (the envelope law explains part), the clips were not run and part of the gap is unexplained.
