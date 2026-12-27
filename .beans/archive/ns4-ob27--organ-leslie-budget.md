---
# ns4-ob27
title: 'Organ and Leslie firmware paths: record what keeps them opt-in'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
audio-remaining rows 9 and 16: firmware organ stages and the Leslie are opt-in for CPU.

## Higher Goal
Make them default once they fit the budget and are validated.

## Acceptance Criteria
- [x] Block times for each path; instruction counts for each except `organ-bass` (exact) and `organ-b3-exact`.
- [x] A verdict per path naming what is missing.

## Out of Scope
Code changes and default flips.

## Summary of Changes
[organ-leslie-budget-2026-12-27](../../docs/research/organ-leslie-budget-2026-12-27.md). No path was flipped.
