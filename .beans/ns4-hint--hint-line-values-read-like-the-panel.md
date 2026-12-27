---
# ns4-hint
title: 'Remove the uncompiled parameter hint line'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T23:20:00Z
updated_at: 2026-12-27T02:30:00Z
---

## Context
`panel/param_hint/` was declared by no module after the classic panel was removed, so it was never compiled and its tests never ran. The first version of this task changed its number formats, which changed nothing the user sees.

## Higher Goal
The source and the specs describe only what the app does.

## Acceptance Criteria
- [x] `panel/param_hint/` and the test that read its label table are deleted
- [x] `visual-style-and-panel.md` says the hint line is not implemented

## Out of Scope
Building a hint line in the Modern UI. Knob value text there is already cut like the panel (ns4-pv3t).

## Summary of Changes
Deleted the dead module, its `verified-baseline.txt` lines and the stale spec section.
