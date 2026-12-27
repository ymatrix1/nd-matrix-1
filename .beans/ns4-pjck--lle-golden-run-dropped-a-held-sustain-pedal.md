---
# ns4-pjck
title: 'LLE golden run dropped a held sustain pedal'
status: completed
type: bug
priority: normal
created_at: 2026-12-26T21:00:00Z
updated_at: 2026-12-26T21:00:00Z
parent: ns4-lle1
---

## Context
[synth-sustped](../docs/research/synth-sustped.md) s6: a golden run released a pedal-held note near tick 20,190, and the synth tap never released.

## Higher Goal
Pedal and release checks on the LLE can be trusted.

## Acceptance Criteria
- [x] Cause of the dropped pedal named and fixed, with tests
- [x] Cause of the tap not releasing named

## Out of Scope
Decoding the pedal jacks; moving the synth tap behind the amp envelope.

## Summary of Changes
The firmware reads the pedal jack once after boot and the reading replaced the MIDI pedal. Runs with a scripted hold pedal now run that read before tick 0. The tap reads ahead of the amp envelope (documented). [lle-pedal-jack](../docs/research/lle-pedal-jack.md).
