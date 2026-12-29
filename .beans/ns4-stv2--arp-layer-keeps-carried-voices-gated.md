---
# ns4-stv2
title: 'Voices carried across a program change stay gated when the new layer runs an arpeggiator'
status: todo
type: bug
priority: high
created_at: 2026-12-28T20:00:00Z
updated_at: 2026-12-28T20:00:00Z
parent: ns4-4qrk
---

## Context
With `seamless_sound_change` (default) sounding sample voices are retired, not cut. `SynthLayer::note_off` returns early when the layer's arpeggiator consumes notes, so a key released after a change to such a program never clears the gate of the carried voices. `stress_sweep`: `Wind Section 1` to `Night Gaunts Whl` leaves 7 voices gated, `Guitar Concerto` to `Pinky Lead` 3, all rates and block sizes; 0 with `--legacy-sound-change-cut`. A temporary probe (poly: 0 gated, mono: 0, arp: 2) confirms the path. `Unclocked Pad` to `Forlorn Whl` (1 voice, no arpeggiator) is not explained.

## Higher Goal
A released key releases its voices, and the 48 voice pool is not eaten by a program change.

## Acceptance Criteria
- [ ] Regression test: note on, sound change, arpeggiator on, note off leaves no gated retired voice
- [ ] `Unclocked Pad` case explained
- [ ] `stress_sweep` reports 0 stuck programs

## Out of Scope
Reverting seamless sound change.

## Summary of Changes

Not started. Evidence: `docs/research/flip-integration-check-2026-12-28.md`.
