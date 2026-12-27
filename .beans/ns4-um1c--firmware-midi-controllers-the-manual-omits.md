---
# ns4-um1c
title: 'Behaviour the manual does not describe: MIDI controllers of the firmware'
status: completed
type: task
priority: normal
created_at: 2026-12-27T03:00:00Z
updated_at: 2026-12-27T03:00:00Z
---

## Context
The owner approved finding firmware behaviour the Stage 4 manual does not describe and porting what a player hears or does.

## Higher Goal
The emulator reacts to a controller the way the instrument does.

## Acceptance Criteria
- [x] Inventory with evidence in `docs/research/undocumented-midi-cc.md`
- [x] CC 10, 45, 46, 58, 78, 106, 111 ported, with `--legacy-midi-cc`

## Out of Scope
The untraced controllers and the sweep of keys, chords and DSP images: bean `ns4-mcfu`. Controllers Appendix II lists that the engine does not wire yet; factory test mode.

## Summary of Changes
`engine/firmware_cc.rs`, `tools/arm_midi_cc.py`, research note, spec section 3.2.
