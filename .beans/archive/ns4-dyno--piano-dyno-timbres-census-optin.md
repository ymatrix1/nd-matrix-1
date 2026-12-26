---
# ns4-dyno
title: 'Piano Dyno1/Dyno2: census names the firmware timbre switch'
status: completed
type: task
priority: normal
created_at: 2026-12-24T19:30:00Z
updated_at: 2026-12-24T19:30:00Z
parent: ns4-trkb
---

## Context
The feature gap census listed Dyno1/Dyno2 (9 factory programs) with no opt-in switch.

## Higher Goal
Port queue built from the census must not repeat done work.

## Acceptance Criteria
- [x] Rule `piano.timbre.dyno` names `piano_timbre_gain`, with a test

## Out of Scope
Changing the default; a hardware comparison.

## Summary of Changes
`--firmware-piano-timbre` already maps Dyno1/Dyno2 on Electric sounds to modes `0x16`/`0x17` (per-note gain, and the filter with `NS4_WAVE_TABLES`). Census rule, note row and data row fixed. No code port was needed.
