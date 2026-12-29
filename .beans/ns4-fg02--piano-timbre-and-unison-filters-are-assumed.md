---
# ns4-fg02
title: 'Piano: Timbre and Unison defaults are assumed, Clav variation is never read'
status: todo
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): Soft/Mid/Bright 80 programs, Dyno 9, Clav rockers 5, Unison 14. The stored `variation` (6 programs) has no engine reader.

## Higher Goal
Stored Timbre and Unison sound as on the hardware.

## Acceptance Criteria
- [ ] `piano_timbre_gain` and `piano_unison` compared with the LLE
- [ ] Each one default on, or the reason recorded

## Out of Scope
Sample velocity timbre.

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Timbre has no LLE audio comparison (possible after #1947).
