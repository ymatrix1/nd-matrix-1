---
# ns4-s5fw
title: 'Default firmware sample pitch and loop (D1769)'
status: completed
type: task
priority: normal
created_at: 2026-12-26T22:30:00Z
updated_at: 2026-12-27T01:00:00Z
parent: ns4-lle1
---

## Context
[audio-remaining](../../docs/research/audio-remaining.md) rank 5: `--sample-pitch fw` and `--sample-loop-fw` were opt-in; the default picked the wrong zone on about a quarter of the sample voices.

## Higher Goal
The default engine plays what the firmware plays, wherever it was validated against the firmware or the LLE.

## Acceptance Criteria
- [x] Each part of the two switches checked for what it rests on
- [x] Verified parts default, with opt-outs; ASSUMED parts stay opt-in (D1769)
- [x] Unit tests; loop compared with the SY ring
- [x] LLE census before and after, 384 program sweep
- [ ] 17 clip mean: the video is not in this environment

## Out of Scope
Sample Unison neighbours and Mono / Legato octave slots as defaults; a hardware recording.

## Summary of Changes
See [D1769](../../docs/decisions/D1769-firmware-sample-pitch-and-loop-default.md) and [sample-pitch-census](../../docs/research/sample-pitch-census.md) section 14.
