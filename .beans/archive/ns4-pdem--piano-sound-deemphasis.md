---
# ns4-pdem
title: 'Piano sound de-emphasis (section 0 of the layer filter)'
status: completed
type: task
created_at: 2026-12-24T18:00:00Z
updated_at: 2026-12-24T18:00:00Z
parent: ns4-trkb
---

## Context
Section 0 of the piano layer filter was left unity; its row was not decoded.

## Higher Goal
The piano sample path as the firmware colours it.

## Acceptance Criteria
- [x] Row source found and run on the ARM for every factory sound (`tools/arm_piano_deemphasis.py`)
- [x] Ported opt-in with tests; default render identical

## Out of Scope
Default flip, audio comparison.

## Summary of Changes
`piano/deemphasis.rs`, `--firmware-piano-deemphasis`. 280 factory programs play a sound with a row.
