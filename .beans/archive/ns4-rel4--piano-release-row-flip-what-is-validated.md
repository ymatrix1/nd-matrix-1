---
# ns4-rel4
title: 'Piano release row: flip what is validated'
status: completed
type: task
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T03:00:00Z
parent: ns4-trkb
---

## Context
Row 4 of `docs/research/audio-remaining.md`: release, key-up, Soft Release, Dyn Comp, Unison, String Res.

## Higher Goal
The default piano matches the firmware where that is checked.

## Acceptance Criteria
- [x] Key-up clipping explained
- [x] Validated switches default, with opt-out, decision, renders and the 384 sweep
- [x] Others stay opt-in with the reason

## Out of Scope
Effect headroom; a hardware recording.

## Summary of Changes
`--piano-keyup-fw` and the Dyn Comp law are default (`--legacy-piano-keyup`, `--legacy-piano-dyn-comp-law`). Key-up under Dyn Comp ported. See `docs/research/piano-release-flips.md`.
