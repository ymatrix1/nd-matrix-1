---
# ns4-envc
title: 'Modern UI: Synth envelope times, Mod release and velocity settings'
status: completed
type: task
priority: normal
created_at: 2026-12-27T16:00:00Z
updated_at: 2026-12-27T16:00:00Z
parent: ns4-ctrl
---

## Context
Audit of 2026-11-28: amp velocity is set on layers of up to 114 programs per level. The Modern UI had no velocity settings, no Mod release, and its envelope knobs stopped at 1 s, so a stored longer time or Hold could not be shown or set.

## Higher Goal
The envelope section shows and edits what a program stores.

## Acceptance Criteria
- [x] Amp and Mod A / D / R use the instrument's 128 times, up to Hold
- [x] Mod release, Osc Env velocity and Amp velocity controls, per layer, with host parameters and readback

## Out of Scope
Envelope graphs and the three display dials as such.

## Summary of Changes
`bays/synth/time_knob.rs`, `modern_ui/synth_env.rs`, 3 host parameters per layer.
