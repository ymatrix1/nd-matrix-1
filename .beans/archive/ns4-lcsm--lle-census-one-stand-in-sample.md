---
# ns4-lcsm
title: 'LLE census uses one stand-in sample on every Sample layer'
status: completed
type: task
priority: normal
created_at: 2026-12-30T15:30:00Z
updated_at: 2026-12-31T23:50:00Z
---

## Context
Sample level figures are therefore not parity figures (`docs/research/lle-sy-layers-census.md`, `lle-program-census-384.md`). Archived ns4-jejc may cover part: check first.

Found by a review of the cloud sessions before archiving them, at main `ed0aecf6f`.

## Higher Goal
The oracle plays what the program names.

## Acceptance Criteria
- [x] Each lane loads its program sample, or a recorded reason

## Out of Scope
Anything not named above.

## Summary of Changes
The full census already loads each layer's program sample; all 113 factory programs with a sounding Sample layer resolve it, and `sample_stand_in` now records any layer that does not. The older `lle_golden` lanes keep one stand-in because their scenario binds one file ([lle-census-sample-per-layer](../../docs/research/lle-census-sample-per-layer.md)).
