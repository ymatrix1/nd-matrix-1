---
# ns4-rsw7
title: 'Undo, recall and paste keep the run switches'
status: completed
type: bug
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
A stored layer is a clone with the run switches of the moment it was stored, so a switch turned on afterwards went back to off on Undo, Redo, recall and paste. Layer Init also dropped `mono_return_law` (PR 1283), `fw_filter_drive`, `osc_ctrl_env_fw_velocity` and `firmware_string_res`.

## Higher Goal
Run switches (command line, firmware panel) are not program data: only the person changes them.

## Acceptance Criteria
- [x] Failing tests first, then fixed
- [x] Layer Init, Undo, Redo, recall, program paste, layer paste and swap keep the switches
- [x] A new `FirmwareOptions` field fails a test until the tests turn it on
- [x] No allocator call in the audio callback

## Out of Scope
The engine-level options outside the layers; Rotary mic and stop controls, detuned copies, crosstalk, `percussion_poly` and `drawbar_live` are sound edits and travel with the stored layer.

## Summary of Changes
`keep_run_switches` / `exchange_run_switches` used by every path that replaces a layer; specs updated; `engine/tests_run_switches_survive.rs`.
