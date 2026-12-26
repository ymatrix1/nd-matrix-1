---
# ns4-airfd
title: 'LLE 9 to 18 kHz: does the 2:1 step fold energy into the band'
status: completed
type: task
created_at: 2026-12-26T04:00:00Z
updated_at: 2026-12-26T04:00:00Z
---

**Context**: `native-vs-lle-full-sound.md` section 8 leaves a synth gap open and names the oracle's unfiltered 2:1 step as a possible part.

**Higher Goal**: Know which side of the 9 to 18 kHz gap to work on.

**Acceptance Criteria**
- [x] Fold-in bounded on every synth program that agrees below 9 kHz
- [x] Default and firmware FX rate compared

**Out of Scope**: attributing the excess; organ and sample programs.

**Summary of Changes**
The step folds at most 1.0 dB (26 programs, median 0.00). Research note and data; section 8 row updated.
