---
# ns4-pfev
title: 'Evidence for the key-up, release time and String Res gate switches'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context

Three piano opt-ins had open evidence items before a default flip could be judged.

## Higher Goal

Defaults that follow the firmware where the evidence holds.

## Acceptance Criteria

- [x] `--piano-keyup-fw`: unit mapping checked by test, clipping measured on the factory bank
- [x] `--firmware-piano-release-time`: law check committed and run on the ARM
- [x] `--firmware-piano-string-res-gate`: gate run on the ARM

## Out of Scope

Default flips; shaped and ramp release envelopes; hardware recordings.

## Summary of Changes

`tools/arm_piano_release_time.py`, `tools/arm_piano_string_res_gate.py`, `piano/keyup_unit_tests.rs`, the ARM's 21.475 s ceiling, research notes. Key-up stays opt-in (three programs newly clip).
