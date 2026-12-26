---
# ns4-smpc
title: 'SAMPLES pitch and zone of the factory programs against the LLE'
status: completed
type: task
priority: normal
created_at: 2026-12-23T08:00:00Z
updated_at: 2026-12-23T16:00:00Z
parent: ns4-lle1
---

## Context
`--sample-pitch fw` (D35, D65) stayed opt-in while the writer of the pitch entry `e` was unknown. It is known since [sy-pitch-sport3](../../docs/research/sy-pitch-sport3.md).

## Higher Goal
The native core matches the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] Pitch and zone of the SAMPLE voices of the factory programs compared with the LLE
- [x] What does not match is fixed or recorded
- [x] Sample loops: validated, or the reason they cannot be

## Out of Scope
Flipping the `--sample-pitch` default; Unison on sample layers (`ns4-9z13`); legato, glide and vibrato on sample layers.

## Summary of Changes
`sample_pitch_native` and `tools/sample_pitch_census.py`. `\0map` records read from `0x526` (stroke 0 kept, `vel_max` of the right record); with `sample_pitch_fw` the layer octave picks the zone. Results and open cases: [sample-pitch-census](../../docs/research/sample-pitch-census.md). Loops cannot be checked on the LLE.

Follow-up (2026-12-23): the census now pairs LLE and native voices one to one. That found the PITCH tune case (research note section 4): with `sample_pitch_fw` the whole semitones go into the key of the table entry. Plain voices stay 904 of 917 within 0.02 cents; Unison is 105 of 128.
Follow-up 2 (2026-12-23): `tools/sample_tune_check.py` confirms coarse into the table entry and fine into the zone word (10 of 10); the engine takes the nearest semitone as coarse. The summary now counts native voices with no LLE voice: 120, of which 36 have no LLE voice at all and are not validated.
Follow-up 3 (2026-12-23): vibrato, glide and Legato on a sample layer, and the Mono / Legato octave zones, measured with `tools/sample_follow_check.py` and ported under `sample_pitch_fw` (research note section 8). The default is unchanged.
