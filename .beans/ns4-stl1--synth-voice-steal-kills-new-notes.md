---
# ns4-stl1
title: A full synth layer cuts the note it has just started
status: completed
type: bug
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

**Context**
With all 16 voices of a layer in use, the allocator cut the voice with the lowest amp envelope. A note still in its attack is that voice, so two quick notes on a full layer left only the second.

**Higher Goal**
Every key pressed sounds.

**Acceptance Criteria**
- [x] A new note on a full layer is not cut by the next one
- [x] A released voice is cut before a held one
- [x] Tests that fail without the fix
- [ ] D22 guard run on the owner's machine

**Out of Scope**
The 48 voice shared pool (`--synth-fw-voice-pool`); piano voice allocation.

**Summary of Changes**
`trigger_voice` uses `pool_victim` (released first, then oldest note-on) with the pool switched off too.
