---
# ns4-tpfw
title: 'Master Clock pedal tap: four taps, mean interval, at most 240 BPM'
status: completed
type: task
priority: low
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
OQ65 waited on hardware for the Master Clock. The booted ARM shows how taps become a tempo.

## Higher Goal
Answer "needs hardware" items from the firmware.

## Acceptance Criteria
- [x] Committed ARM check (`tools/arm_tap_tempo.py`)
- [x] Engine and panel tap follow it

## Out of Scope
The dial range, KB Sync Soft, the external MIDI clock law.

## Summary of Changes
`engine/tap_tempo.rs` (new), panel tap window and clamp, `--legacy-tap-tempo`, spec, research, D1617.
