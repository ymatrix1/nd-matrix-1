---
# ns4-zoct
title: 'The sample zone follows the layer octave'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T23:00:00Z
updated_at: 2026-12-26T23:00:00Z
---

## Context
[forum-resonance-hey-brother-hardware](../docs/research/forum-resonance-hey-brother-hardware.md) finding 1.

## Higher Goal
Play the recording the firmware plays.

## Acceptance Criteria
- [x] Zone by the key with the layer octave, pitch unchanged
- [x] `--legacy-synth-sample-zone-octave`

## Out of Scope
The firmware pitch law (`--sample-pitch fw`).

## Summary of Changes
`SynthLayer::sample_zone_octave`.
