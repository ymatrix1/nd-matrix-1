---
# ns4-rvrw
title: 'Reverb multi-tap: firmware pointer words on by default'
status: completed
type: task
created_at: 2026-12-23T12:00:00Z
updated_at: 2026-12-23T12:00:00Z
---

## Context
The firmware pointer words of the multi-tap reverb were opt-in (PR 1268, ns4-tmrf). The owner approved adding them to the default flips ("It goes into the flip" (translated from Portuguese), relayed by the orchestrating session).

## Higher Goal
Native reverb types 2..11 run what the firmware sends.

## Acceptance Criteria
- [x] On by default; `--legacy-reverb-ring-words`, `--legacy-fx-ports` and `--legacy-all` restore the captured words
- [x] `--fx-reverb-sharc-bounds` stays off
- [x] 384-program sweep before and after
- [x] Tests, golden values, specs and decision record

## Out of Scope
The other switches of PR 1314. Hardware tail recording.

## Summary of Changes
`FirmwareFx::ALL` turns `reverb_ring_words` on; new `render_opts_reverb.rs` opt-out; `program_sweep` takes it.
