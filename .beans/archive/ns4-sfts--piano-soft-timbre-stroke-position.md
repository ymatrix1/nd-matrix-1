---
# ns4-sfts
title: 'Piano Soft timbre on grand and upright: stroke position'
status: completed
type: task
created_at: 2026-12-24T15:00:00Z
updated_at: 2026-12-24T15:00:00Z
parent: ns4-trkb
---

## Context
Timbre mode `0x19` (Soft on classes 5 and 6) had one firmware word the port did not model.

## Higher Goal
`--firmware-piano-timbre` plays Soft on acoustic pianos as the firmware does.

## Acceptance Criteria
- [x] The word identified and run on the ARM (`tools/arm_piano_soft_stroke.py`)
- [x] Ported under the existing opt-in with tests; default render identical

## Out of Scope
Flipping the default, the damper-down path without pedal voices, the filter.

## Summary of Changes
`piano/soft_stroke.rs`: the stroke position is raised, the level index is not. 8 factory programs.
