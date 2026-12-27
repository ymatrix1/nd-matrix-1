---
# ns4-voic
title: 'Modern UI: Synth Mono / Legato, Glide and Unison'
status: completed
type: task
priority: normal
created_at: 2026-12-27T15:00:00Z
updated_at: 2026-12-27T15:00:00Z
parent: ns4-ctrl
---

## Context
Audit of 2026-11-28, over 289 synth programs: Unison on at 1 to 3 on layers of up to 72 programs per level, Mono on 34, glide above zero on about 30. The Modern UI showed none of the three.

## Higher Goal
What a program stores for the voice section can be seen and edited.

## Acceptance Criteria
- [x] Mono, Legato, Glide and Unison in the Synth bay, per layer, filled by a program load
- [x] Plugin readback from the existing `synthx_*` parameters
- [x] Control ratchet shrinks by 3

## Out of Scope
Unison sound (ns4-om1b, draft #1871), Octave limits.

## Summary of Changes
`modern_ui/synth_voice.rs`, `bays/synth/voice_row.rs`.
