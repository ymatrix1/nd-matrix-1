---
# ns4-mcfu
title: 'Firmware MIDI controllers: trace what is still open'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T17:10:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
PR 1836 ([D1836](../docs/decisions/D1836-midi-controllers-the-manual-omits.md)) ports CC 10, 45, 46, 58, 78, 106 and 111. These two items stayed open when it merged ([undocumented-midi-cc](../docs/research/undocumented-midi-cc.md)).

## Higher Goal
A controller or DAW moves the same things as on the instrument.

## Acceptance Criteria
- [x] CC 84, 91, 105, 114, poly pressure and SysEx traced ([midi-cc-open-controllers](../docs/research/midi-cc-open-controllers.md); the meaning of CC 91 / 105 is not established)
- [ ] Panel button combinations and DSP images swept

## Out of Scope
Controllers that Appendix II of the manual lists and the engine does not wire yet; factory test mode.

## Summary of Changes
Poly key pressure acts as channel aftertouch, as in the firmware, under `--firmware-appendix-cc` (opt-in, D2004). `tools/arm_midi_cc_open.py` reproduces the value laws and the event consumers. Still open: button combinations and DSP images.

## Triage 2026-12-29

State at main `48c07c6b`: not started. CC84/91/105/114, poly pressure, SysEx, combinations and DSP images.
