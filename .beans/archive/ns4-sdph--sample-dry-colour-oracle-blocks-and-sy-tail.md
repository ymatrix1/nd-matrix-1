---
# ns4-sdph
title: 'Sample dry colour: oracle block artefact and the SY tail filter'
status: completed
type: task
priority: normal
created_at: 2026-12-23T06:00:00Z
updated_at: 2026-12-23T12:00:00Z
parent: ns4-lle1
---

## Context
The SAMPLE programs differ from the LLE in dry colour (median over the 4 dB limit, native darker in the treble).

## Higher Goal
The native core matches the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] The cause is shown by measurement
- [x] The oracle artefact is fixed and tested
- [x] The firmware behaviour is ported, with a run switch that survives Layer Init
- [ ] Default flip (needs the D22 clip guard)

## Out of Scope
Sample pitch and octave (`ns4-fsm1`), organ words of the strip.

## Summary of Changes
`docs/research/sample-deemphasis.md`: voice buses at half rate in the firmware routing, per-stroke tail filter in the harness and behind `--sample-deemphasis`.
