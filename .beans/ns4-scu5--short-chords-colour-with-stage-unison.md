---
# ns4-scu5
title: 'Short Chords colour is 13 dB from the LLE with stage Unison on'
status: todo
type: task
priority: normal
created_at: 2026-12-28T18:00:00Z
updated_at: 2026-12-28T18:00:00Z
parent: ns4-4qrk
---

## Context
`Short Chords` dry third octave colour gap against the LLE: 13.4 dB by default, 8.3 dB with `--legacy-synth-stage-unison`. The level goes the other way: 3.0 against -7.1 dB native minus LLE (synth median about +10.5). Both are outside the census limits.

## Higher Goal
Stage Unison matches the firmware on sample based layers too.

## Acceptance Criteria
- [ ] Unison detune, pan and gain of this program compared word by word with the LLE
- [ ] Cause fixed or recorded

## Out of Scope
Reverting D1666.

## Summary of Changes

Not started. Evidence: `docs/research/flip-integration-check-2026-12-28.md`.
