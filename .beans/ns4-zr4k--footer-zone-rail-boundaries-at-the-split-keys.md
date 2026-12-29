---
# ns4-zr4k
title: 'Modern UI: footer zone rail boundaries at the split keys'
status: completed
type: bug
created_at: 2026-12-27T16:10:00Z
updated_at: 2026-12-27T16:10:00Z
---

## Context
The footer zone rail drew four equal quarters, so the Z1..Z4 boundaries fell in the middle of keys and ignored the split points of the program (reported by the owner).

## Higher Goal
The panel shows where the keyboard is split, as the instrument does with its split LEDs (manual p.39).

## Acceptance Criteria
- [x] Each boundary is at the left edge of the split key on the keybed below (shared geometry)
- [x] As many zones as active split points plus one
- [x] Points outside C2..C6 are named at the ends of the rail
- [x] Crossfade splits are marked
- [x] Unit tests for the boundary positions

## Out of Scope
Editing split points in the Modern UI; drawing split marks while the keys are hidden.

## Summary of Changes
- New `modern_ui/zone_rail.rs` and `modern_ui/keybed_geometry.rs`; the rail left `footer.rs`.
- Spec `docs/specs/morph-and-zones.md` section 2 and manual matrix rows M15-05, M39-42 updated.
