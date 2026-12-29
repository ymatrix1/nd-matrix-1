---
# ns4-uncs
title: Synth Unison and firmware cutoff census against the LLE, with CPU cost
status: completed
type: task
priority: normal
created_at: 2026-12-29T19:00:00Z
updated_at: 2026-12-29T21:00:00Z
---

**Context**: audio-remaining rows 1 and 3 left the factory census of the Unison switches and their CPU cost unrun.

**Higher Goal**: the native synth matches the firmware, LLE as oracle.

**Acceptance Criteria**
- [x] Unison census over the factory bank with the three switches
- [x] CPU cost measured
- [x] Programs further from the LLE with `--synth-fw-cutoff` analysed

**Out of Scope**: default flips (D22), code changes.

## Summary of Changes

[synth-unison-census](../docs/research/synth-unison-census.md), two data files, rows 1 and 3 of audio-remaining, stale lines in synth-unison-width and synth-unison-phase.
