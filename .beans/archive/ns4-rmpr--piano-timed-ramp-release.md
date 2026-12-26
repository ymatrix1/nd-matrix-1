---
# ns4-rmpr
title: 'Piano timed-ramp release without Soft Release'
status: completed
type: task
created_at: 2026-12-24T16:00:00Z
updated_at: 2026-12-24T16:00:00Z
parent: ns4-trkb
---

## Context
Release type 1 had no normal envelope: the harness saw a hold word and nothing after it.

## Higher Goal
Firmware-exact piano release under `--firmware-piano-release-time`.

## Acceptance Criteria
- [x] Cause found (DSP read the emulator did not answer) and the written words traced
- [x] Ported under the existing opt-in with tests; default render identical

## Out of Scope
Default flip, `--piano-slew-fw`, shaped releases.

## Summary of Changes
`piano/ramp_release.rs`, `tools/arm_piano_ramp_release.py`, research note. 9 factory programs.
