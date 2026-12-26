---
# ns4-pstp
title: 'Pipe wheel steps from the ARM increment words'
status: completed
type: task
priority: normal
created_at: 2026-12-24T03:50:00Z
updated_at: 2026-12-24T03:50:00Z
---

**Context**: The default Pipe bank steps a 12-TET ladder with a rounded detune table. The ARM writes one increment word per element and a Fine Tune word.

**Higher Goal**: The native organ lanes follow the firmware lane.

**Acceptance Criteria**
- [x] The increment tables and the Fine Tune table are read from the user's OS update file (v1.66, v1.68)
- [x] Opt-in switch `--pipe-steps on`; default audio unchanged
- [x] No allocation on switching or rendering

**Out of Scope**: default flips; an LLE audio comparison.

## Summary of Changes

`organ/pipe_steps.rs`, `ToneBank::retune_steps`, switch `--pipe-steps`, spec organ-engine 3.1.1.
