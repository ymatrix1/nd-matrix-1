---
# ns4-flsw
title: 'Modern UI: Filter ON and the LP+HP type'
status: completed
type: task
priority: normal
created_at: 2026-12-27T19:00:00Z
updated_at: 2026-12-27T19:00:00Z
parent: ns4-ctrl
---

## Context
The Modern UI could not show or switch the filter off (stored off on layers of 86 factory programs) and had no LP+HP type (40 programs).

## Higher Goal
The filter section shows and edits what a program stores.

## Acceptance Criteria
- [x] Filter On and LP+HP chips per layer, Res reads Freq HP
- [x] Host parameters and readback

## Out of Scope
Drive steps, filter GROUP.

## Summary of Changes
`SynthParam::FilterLpHp`, chips in `bays/synth/filter_env.rs`, `syntht_filter_on` and `syntht_filter_lp_hp`.
