---
# ns4-sbrv
title: 'Modern UI: Synth bay review notes (Vel chip, envelope drag, host glide)'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T16:00:00Z
updated_at: 2026-12-27T16:00:00Z
parent: ns4-ctrl
---

## Context
Three review notes on #1881 and #1882 were still open: the Vel chip read as a fifth KBD TRK option; in the plugin a slow drag stuck on filter envelope times that the step table repeats; a host glide above 2 s/oct read as 10 on the knob and the next move cut it to under 2.

## Higher Goal
The Synth bay reads as what it does, and editing in the plugin does not fight the host value.

## Acceptance Criteria
- [x] Vel is separated from KBD TRK and captioned
- [x] A slow drag crosses repeated envelope times
- [x] A host glide above 2 s/oct is shown and edited from its value

## Out of Scope
Layout changes, the range of the host parameters, the classic panel pot.

## Summary of Changes
`bays/synth/filter_env.rs` (separator and caption), `synth_filter.rs` (`follow_secs`), `synth_voice.rs` and `bays/synth/voice_row.rs` (glide above the scale).

After merging `main`: `bays/synth/time_knob.rs` had the same stuck upward drag on repeated times; it now steps past them (`a_slow_drag_up_crosses_a_repeated_time`).
