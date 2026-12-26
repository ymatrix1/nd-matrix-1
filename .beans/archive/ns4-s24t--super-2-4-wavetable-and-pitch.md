---
# ns4-s24t
title: 'Synth: SUPER 2..4 load their own wavetable at the stage pitch'
status: completed
type: bug
priority: normal
created_at: 2026-12-24T02:20:00Z
updated_at: 2026-12-24T12:20:00Z
---

## Context
SUPER 2..4 were 1.2 dB louder and 2 to 3 dB wider than the LLE at Unison 3, although the word mix matches the stage model (pull request 1423).

## Higher Goal
Unison parity of the SUPER waves with the firmware.

## Acceptance Criteria
- [x] Stage inputs of the running LLE traced
- [x] Port reads each wave's registry table and takes the SY increment as the stage pitch
- [x] LLE comparison at Unison 1 and 3, one note per wave

## Out of Scope
The WAVE bank's band index; the SUPER 4 layer of Lush Pluck.

## Summary of Changes
`FwStage::Super24(wave)` reads registry table 8 / 24 / 25 and passes `i_sy` to the band index and fade. D1452, pull request 1452.
