---
# ns4-fdr4
title: 'Filter drive raises two synth programs about 6 dB over the LLE level pattern'
status: completed
type: task
priority: normal
created_at: 2026-12-28T18:00:00Z
updated_at: 2026-12-30T22:00:00Z
parent: ns4-4qrk
---

## Context
One note, firmware routing. Native minus LLE level: `80s Sci-Fi` +16.6 dB (+10.5 with `--legacy-synth-filter-drive`), `Statement Syn Bs` +16.5 dB (+9.5). The synth median of this oracle setup is about +10.5 dB (D1595 makes the switch default). Colour does not move. Ladder24 makeup is read from the OS file.

## Higher Goal
The drive level matches the firmware.

## Acceptance Criteria
- [x] Level of the drive / makeup stage measured in the LLE on both programs, and on a drive sweep
- [x] Native law corrected or the LLE difference explained

## Out of Scope
Tuning a gain to clips.

## Summary of Changes

Explained, no code change: the drive stage and the makeup gain follow the LLE; the 6 dB is in front of the filter (it is there with the filter off) and the legacy path hid it. [synth-filter-drive](../../docs/research/synth-filter-drive.md). The source of the excess is not traced.
