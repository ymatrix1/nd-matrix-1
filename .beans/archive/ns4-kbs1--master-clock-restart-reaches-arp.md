---
# ns4-kbs1
title: 'Master Clock keyboard sync restarts only Pump, not the arpeggiator'
status: completed
type: task
priority: normal
created_at: 2026-12-27T01:40:00Z
updated_at: 2026-12-27T02:30:00Z
---

## Context
Manual audit gap: `--pump-clock-kbd-restart` restarts the PUMP clock word only.

## Higher Goal
The native core matches the firmware.

## Acceptance Criteria
- [x] The ARM's restart targets established (arpeggiator pattern players and the position word; no LFO, no delay)
- [x] A master-clocked arpeggiator restarts under the same switch, with a test that fails without it

## Out of Scope
Making the switch default (two conditions stay ASSUMED). External MIDI clock blocking the restart.

## Summary of Changes
`synth/perf.rs`, `engine/clock_sync.rs`, `tools/arm_master_restart.py`, research and spec.
