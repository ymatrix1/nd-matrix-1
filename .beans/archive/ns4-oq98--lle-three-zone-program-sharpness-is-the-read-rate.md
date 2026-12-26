---
# ns4-oq98
title: 'LLE three-zone program sharpness: check the read rate'
status: completed
type: task
created_at: 2026-12-26T03:00:00Z
updated_at: 2026-12-26T03:00:00Z
---

**Context**: OQ98: the LLE played one three-zone forum program 1.7 to 1.8 semitones sharp. `audio-remaining.md` section 2.

**Higher Goal**: Know which LLE faults are real before the native core is measured against it.

**Acceptance Criteria**
- [x] LLE pitch measured against the native core on split and synth programs
- [x] A tracked tool reads each WAV at its own rate, with tests

**Out of Scope**: rerunning the forum program (local file of the owner).

**Summary of Changes**
The offset has the size of a 43,402 Hz WAV read at 48,000 Hz (1.74 st). At the header rate the LLE is within 0.1 st on the factory programs tried. `tools/wav_pitch_offset.py` added; research note, OQ98 and `audio-remaining.md` updated.
