---
# ns4-kcut
title: 'Check the decoded cutoff knob against the firmware recall'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
`synth/fw_knob_words.rs` tagged "stored knob = the sender's value cell" EMPIRICAL because no test compared our decoder with the recorded ARM run.

## Higher Goal
Every default behaviour is backed by the firmware or says why not.

## Acceptance Criteria
- [x] A test compares the decoder's knob of each factory file with the firmware's value cell
- [x] The test fails when the decoder is changed

## Out of Scope
The interpolation between table entries under morph or edits (still ASSUMED).

## Summary of Changes
One test and the tag in `fw_knob_words.rs`.
