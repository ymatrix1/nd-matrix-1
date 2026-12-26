---
# ns4-c24j
title: 'Census 2026-12-24: join the 8 shards into one ranked CSV'
status: completed
type: task
priority: normal
created_at: 2026-12-24T12:00:00Z
updated_at: 2026-12-24T12:00:00Z
parent: ns4-lle1
---

## Context
The LLE against native census ran in 8 shards on main `d89ca1f5` (branches `research/census-1224-part1..8`).

## Higher Goal
One ranked table of the current full-sound gaps.

## Acceptance Criteria
- [x] One CSV with 384 rows, ranked over the whole set
- [x] Totals and worst programs in `docs/research/native-vs-lle-full-sound.md`

## Out of Scope
Diagnosis and fixes of the gaps.

## Summary of Changes
`docs/research/data/census-2026-12-24.csv` and section 7 of the research note.
