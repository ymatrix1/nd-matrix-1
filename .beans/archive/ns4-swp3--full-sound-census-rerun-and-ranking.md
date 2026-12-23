---
# ns4-swp3
title: 'Full-sound census rerun on current main, gaps ranked by cause'
status: completed
type: task
priority: high
created_at: 2026-12-23T06:00:00Z
updated_at: 2026-12-23T06:00:00Z
parent: ns4-lle1
---

## Context
[native-vs-lle-full-sound](../../docs/research/native-vs-lle-full-sound.md) was measured on 2026-12-22. Many engine defaults and the SY oracle changed since.

## Higher Goal
The native core matches the firmware; work goes where it gains the most audio.

## Acceptance Criteria
- [x] Census rerun on current `main` over the factory programs
- [x] Gaps ranked by cause (engine, filter, effect) with the number of programs
- [x] Opt-in switches and synth ablations measured against the same oracle renders
- [x] Research note with how to reproduce

## Out of Scope
Engine changes.

## Summary of Changes
- Note [native-vs-lle-sweep-2026-12-23](../../docs/research/native-vs-lle-sweep-2026-12-23.md) with the ranking and CSVs.
- `lle_census_native --ablate`, `tools/lle_census_ablate.py`, `tools/lle_census_variants.py`.
