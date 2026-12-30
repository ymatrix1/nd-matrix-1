---
# ns4-fwcb
title: Synth firmware cutoff over the factory bank against the LLE
status: completed
type: task
priority: normal
created_at: 2026-12-30T17:00:00Z
updated_at: 2026-12-30T19:00:00Z
---

**Context**: `--synth-fw-cutoff` is the largest synth switch still opt-in; its further programs were not explained.

**Higher Goal**: the native synth matches the firmware, LLE as oracle.

**Acceptance Criteria**
- [x] Every program the switch changes compared with the LLE
- [x] Programs that move away explained
- [x] D2026 checked

**Out of Scope**: the flip (D2026 does not allow it), the 17-clip guard (not run here).

## Summary of Changes

[synth-fw-cutoff](../docs/research/synth-fw-cutoff.md) section 6, one data file, row 1 of audio-remaining.
