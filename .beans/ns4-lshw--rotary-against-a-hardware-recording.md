---
# ns4-lshw
title: 'Rotary against a hardware recording of the Stage 4'
status: completed
type: task
created_at: 2026-12-26T05:00:00Z
updated_at: 2026-12-26T05:00:00Z
---

## Context
A recording of a Stage 4 playing its internal rotary became available.

## Higher Goal
Check the engine rotary, the firmware port and the LLE against hardware.

## Acceptance Criteria
- [x] Speeds, ramps, AM, FM, balance and drive measured, with what cannot be told
- [x] Compared with the engine rotary, `--leslie firmware` and the LLE
- [x] Research note with derived numbers only

## Out of Scope
- Tuning constants to the recording

## Summary of Changes
`docs/research/leslie-hw-clip.md`. Fixes in PRs 1615 and 1616.
