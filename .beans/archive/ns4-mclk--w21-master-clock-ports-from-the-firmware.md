---
# ns4-mclk
title: 'W21: port Soft keyboard sync and the firmware MIDI clock tempo'
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context
Package W21 of the remaining work list: port what PR 1612 marks as answered by the firmware.

## Higher Goal
Firmware parity without hardware.

## Acceptance Criteria
- [x] `Soft` keyboard sync, opt-in, with a committed ARM check
- [x] External MIDI clock estimator and 25..397 range, opt-in, with a committed ARM check

## Out of Scope
Farfisa key stagger (later package), tap tempo (PR 1617). Deferred because open PRs hold the files: dial maximum 240, 12 segment level ladders, arp and LFO clamps. Still open in the research, so not ported: string release envelope, 56 voice sample list.

## Summary of Changes
`engine/clock_sync.rs`, `midi_clock/fw.rs`, `tools/arm_master_clock.py`, D1651, `docs/specs/master-clock.md`.
