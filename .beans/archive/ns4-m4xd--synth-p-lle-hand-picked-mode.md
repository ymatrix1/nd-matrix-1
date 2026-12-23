---
# ns4-m4xd
title: 'synth-p lle keeps the preset wave level after a mode is picked by hand'
status: completed
type: bug
priority: normal
created_at: 2026-12-23T19:40:00Z
updated_at: 2026-12-23T19:40:00Z
parent: ns4-lle1
---

## Context
Review of pull request 1379: the desktop app changes only `osc_mode` when a sample is picked, so `lle_level` keeps the ANALOG wave of the preset.

## Higher Goal
`--synth-p lle` changes measured ANALOG layers only.

## Acceptance Criteria
- [x] A layer not in ANALOG mode renders with the default table under `--synth-p lle`, with a unit test.

## Out of Scope
Other state left over from the preset when the mode changes by hand.

## Summary of Changes
`SynthLayer::effective_p_table` also requires `osc_mode == Analog`.
