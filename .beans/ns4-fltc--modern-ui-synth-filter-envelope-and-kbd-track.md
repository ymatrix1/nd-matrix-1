---
# ns4-fltc
title: 'Modern UI: filter envelope amount, envelope, velocity and KBD TRK'
status: completed
type: task
priority: normal
created_at: 2026-12-27T14:00:00Z
updated_at: 2026-12-27T14:00:00Z
parent: ns4-ctrl
---

## Context
Programs store these on most synth layers (audit of 2026-11-28: filter envelope amount set on about 400 of 581 layers, KBD TRK on about 330, filter velocity on 144), and the Modern UI showed none of them.

## Higher Goal
What a program stores for the filter can be seen and edited.

## Acceptance Criteria
- [x] Env Amt, filter envelope A / D / R, velocity and KBD TRK in the Synth bay, per layer, filled by a program load
- [x] Plugin: host parameters and readback
- [x] Control ratchet shrinks by 4

## Out of Scope
Filter Off and the LP+HP chip, filter GROUP, Osc Env Release.

## Summary of Changes
`modern_ui/synth_filter.rs`, `bays/synth/filter_env.rs`, 4 host parameters per layer (`syntht_filter_env_*`).
