---
# ns4-srvc
title: 'Piano String Res: port the resonance voices of the ARM'
status: completed
type: task
created_at: 2026-12-24T19:00:00Z
updated_at: 2026-12-25T18:00:00Z
parent: ns4-trkb
---

## Context
The ARM resonance job is reachable once its DSP level read is answered (`piano-string-res.md` s5). It starts extra sample voices.

## Higher Goal
Replace the 12 invented resonators (223 factory programs).

## Acceptance Criteria
- [x] The level word the DSP stores at `0x92772` is known (SMP listing: a dB byte; only steers the reuse of quiet voices)
- [x] Voice choice, record and level traced for single strikes over held keys
- [x] Ported opt-in with tests; default render identical

## Out of Scope
Default flip.

## Summary of Changes
`piano/resonance_voices/` behind `--firmware-piano-resonance-voices`; `tools/arm_piano_resonance_voices.py` (16/16 on six pianos); research `piano-resonance-voices.md`. Not ported: rebuild at pedal up, reuse of quiet voices.
