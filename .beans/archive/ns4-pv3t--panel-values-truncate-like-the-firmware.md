---
# ns4-pv3t
title: 'Modern UI knob values truncate and scale like the panel'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T11:00:00Z
updated_at: 2026-12-26T11:00:00Z
---

## Context
[forum-three-programs-hardware-vs-models](../../docs/research/forum-three-programs-hardware-vs-models.md) section 4.

## Higher Goal
The values a player reads match the instrument.

## Acceptance Criteria
- [x] Tests for truncation and the 0..10 scale
- [x] EQ knobs cover the engine's +/-15 dB with one decimal

## Out of Scope
`panel/param_hint/`, which no module declares and so is not compiled.

## Summary of Changes
`modern_ui/widgets.rs`, `modern_ui/bays/effects.rs`, spec table.
