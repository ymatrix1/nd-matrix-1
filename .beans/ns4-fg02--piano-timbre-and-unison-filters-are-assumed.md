---
# ns4-fg02
title: 'Piano: Timbre and Unison defaults are assumed, Clav variation is never read'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T23:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): Soft/Mid/Bright 80 programs, Dyno 9, Clav rockers 5, Unison 14. The stored `variation` (6 programs) has no engine reader.

## Higher Goal
Stored Timbre and Unison sound as on the hardware.

## Acceptance Criteria
- [ ] `piano_timbre_gain` and `piano_unison` compared with the LLE (timbre: level on piano-only programs; unison: release curve only)
- [ ] Each one default on, or the reason recorded

## Out of Scope
Sample velocity timbre.

## Summary of Changes
2026-12-29 ([piano-release-lle-2026-12](../docs/research/piano-release-lle-2026-12.md)): `--firmware-piano-timbre` takes the piano-only programs within 1 dB of the LLE level from 49 to 59 of 67, none further. Unison moves 2 release curves further; width and colour not judged. Both stay opt-in (D22 guard not run). Clav variation not looked at.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Timbre has no LLE audio comparison (possible after #1947).
