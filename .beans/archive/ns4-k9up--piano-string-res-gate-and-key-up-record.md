---
# ns4-k9up
title: 'Piano String Res gate byte, key-up record choice and the shaped / ramp releases'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

Three open items of `docs/research/piano-dyncomp-soft-release.md` s3 to s5 (ns4-pn7u).

## Higher Goal

Piano release and resonance as the firmware plays them, behind default-off switches.

## Acceptance Criteria

- [x] String Res gate on file byte `0x54B`, opt-in, with a unit test
- [x] Key-up record choice of the ARM (EP1, Bright Grand Sml, String Res off), with tests
- [x] Shaped and ramp releases: documented what the ARM sends and why no port
- [x] Default render bit-identical

## Out of Scope

Default flips, `Piano String Res Level`, pedal-lift Soft Release.

## Summary of Changes

`--firmware-piano-string-res-gate`; key-up start position from the note's first voice under the key-up opt-ins; `tools/arm_piano_keyup_select.py`; D1373.
