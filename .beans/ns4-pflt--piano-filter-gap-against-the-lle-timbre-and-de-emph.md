---
# ns4-pflt
title: 'Piano: the kEq and de-emphasis filter gap against the LLE, both switches together'
status: in-progress
type: task
priority: high
created_at: 2027-01-01T16:00:00Z
updated_at: 2027-01-01T16:00:00Z
parent: ns4-tg1t
---

## Context
What is left of the worst piano programs of [lle-piano-post-stage-29](../docs/research/lle-piano-post-stage-29.md) s4 is put down to the `kEq` filter. The LLE runs the layer filter (section 0 de-emphasis, sections 1..11 timbre); the native default runs neither. [D2035](../docs/decisions/D2035-piano-deemphasis-default.md) and [piano-timbre-gain](../docs/research/piano-timbre-gain.md) s11 judged the two opt-ins one at a time.

## Higher Goal
The native piano sounds like the firmware.

## Acceptance Criteria
- [ ] The gap is attributed per program with a committed, reproducible check
- [ ] Every factory program with a piano compared with the LLE, both switches off and on; worse programs listed
- [ ] D2026 conditions stated one by one; no default change unless all hold

## Out of Scope
Tuning to clips, hardware recordings, the wah and sample-layer gaps.

## Summary of Changes
None yet.
