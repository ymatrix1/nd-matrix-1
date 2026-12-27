---
# ns4-t4pr
title: 'LLE synth tap: read the bus behind the amp stage so it releases'
status: completed
type: bug
created_at: 2026-12-27T05:00:00Z
updated_at: 2026-12-27T05:00:00Z
---

**Context**: The synth tap added the voice records ahead of the amp stage, so a note never released and release checks needed the firmware routing (audio-remaining section 2).

**Higher Goal**: The LLE is a usable oracle for the synth envelope.

**Acceptance Criteria**
- [x] Find where the released signal is and tap there
- [x] Check the Vox silence without the firmware routing for the same fault (not the same: routing)

**Out of Scope**: Changing golden or runner defaults; the silent `org1` / `org2` voices.

## Summary of Changes

The tap reads the strip buses `DM(0xB135C + 8 s)` ([synth-voice-output-stage](../docs/research/synth-voice-output-stage.md) s3).
