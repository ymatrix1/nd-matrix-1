---
# ns4-mssl
title: 'A SAMPLES layer without its sample is silent'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T22:30:00Z
updated_at: 2026-12-26T22:30:00Z
---

## Context
[forum-resonance-hey-brother-hardware](../docs/research/forum-resonance-hey-brother-hardware.md) finding 2: a missing sample played a sawtooth.

## Higher Goal
Play what the firmware plays.

## Acceptance Criteria
- [x] Firmware behaviour re-run on the ARM
- [x] Silent by default, with `--legacy-synth-sample-silence`
- [x] A previous program's sample does not stay loaded

## Out of Scope
A CLI or panel message naming the missing file.

## Summary of Changes
`SynthLayer::sample_silence`, D1759.
