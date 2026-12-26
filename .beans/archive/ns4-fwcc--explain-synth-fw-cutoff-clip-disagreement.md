---
# ns4-fwcc
title: 'Explain why --synth-fw-cutoff helps against the LLE and hurts on the hardware clips'
status: completed
type: task
priority: normal
created_at: 2026-12-26T01:00:00Z
updated_at: 2026-12-26T01:00:00Z
---

## Context
The opt-in firmware cutoff is closer to the LLE and further from the 17 hardware clips. Four factory programs were reported worse with the switches.

## Higher Goal
Know whether the port or the evidence is wrong before the switch set is flipped.

## Acceptance Criteria
- [x] Clip programs rendered native with and without the switch and through the LLE.
- [x] The differing stage named, or its absence recorded.
- [x] The four regressed programs explained.
- [x] No default change.

## Out of Scope
Stage unison, Ladder24 above 10 kHz, band pass and drive gaps; re-scoring the hardware clips (not in the repository).

## Summary of Changes
`docs/research/synth-fw-cutoff-clips.md` and its CSV: no cutoff port fault found; the default's factors were fitted on the clips and the replay velocity is assumed; the laser zap stays open; the four programs are not caused by the cutoff switch.
