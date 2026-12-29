---
# ns4-smem
title: 'SOUND MEMORY meters: visible full-width track, label above the bar'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T18:00:00Z
updated_at: 2026-12-27T18:00:00Z
---

## Context
Owner, 2026-12-27, on Settings > SOUND MEMORY: "this looks weird" (translated from Portuguese). The track of the two meters had the colour of the card, so only the fill showed, with the text glued to its left edge.

## Higher Goal
The meters read as used out of capacity.

## Acceptance Criteria
- [x] A visible track as wide as the card, both meters alike
- [x] The numbers above the bar, not clipped
- [x] Readable in the light theme
- [x] Unit test and before/after screenshot
- [ ] Owner has seen the screenshot (before merge)

## Out of Scope
The rest of the Settings drawer.

## Summary of Changes
`meter_row` in `overlays/sound_library.rs` replaces the two `ProgressBar`s.
