---
# ns4-uxc6
title: 'A layer switched on after a program load has no sound of that program'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T16:30:00Z
updated_at: 2026-12-26T16:30:00Z
---

## Context
The load decodes only the sounds of layers that are on; switching another layer on loaded nothing, so it played the previous sound or nothing.

## Higher Goal
A layer plays the program's sound whenever it is switched on.

## Acceptance Criteria
- [x] An off layer's piano and sample decode when it goes on; a newer load or program drops them (library/deferred.rs tests).

## Out of Scope
Other findings of the same UX pass (docs/research/gui-ux-audit-2.md).

## Summary of Changes
deferred_sounds in the panel state, decoded by poll_results; piano-engine spec; correction in the UX report.
