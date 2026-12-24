---
# ns4-cc12
title: CC123 and CC120 are ignored and leave notes stuck
status: completed
type: bug
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

**Context**
`engine/midi_dispatch.rs` had no arm for CC123 (All Notes Off) or CC120 (All Sound Off).

**Higher Goal**
A host or controller can always get rid of a stuck note.

**Acceptance Criteria**
- [x] CC123 releases the keys of its channel, respecting the pedals
- [x] CC120 cuts the voices of the layers the channel plays
- [x] No allocation on the audio path; default render unchanged
- [x] Tests that fail without the fix

**Out of Scope**
The plugin's `MultitimbralPerLayer` direct note route; effect tails; CC124 to CC127; `piano.rs`.

**Summary of Changes**
New `engine/channel_mode.rs`; `cut_voices` for organ, piano (in `piano/pedal_voices.rs`) and synth layers; spec section 3.1.
