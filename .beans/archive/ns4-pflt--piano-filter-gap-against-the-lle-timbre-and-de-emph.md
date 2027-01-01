---
# ns4-pflt
title: 'Piano: the kEq and de-emphasis filter gap against the LLE, both switches together'
status: completed
type: task
priority: high
created_at: 2027-01-01T16:00:00Z
updated_at: 2027-01-01T16:00:00Z
parent: ns4-tg1t
---

## Context
What is left of the worst piano programs of [lle-piano-post-stage-29](../../docs/research/lle-piano-post-stage-29.md) s4 is put down to the `kEq` filter. The LLE runs the layer filter (section 0 de-emphasis, sections 1..11 timbre); the native default runs neither. [D2035](../../docs/decisions/D2035-piano-deemphasis-default.md) and [piano-timbre-gain](../../docs/research/piano-timbre-gain.md) s11 judged the two opt-ins one at a time.

## Higher Goal
The native piano sounds like the firmware.

## Acceptance Criteria
- [x] The gap is attributed per program with a committed, reproducible check
- [x] Every factory program with a piano compared with the LLE, both switches off and on; worse programs listed
- [x] D2026 conditions stated one by one; no default change unless all hold

## Out of Scope
Tuning to clips, hardware recordings, the wah and sample-layer gaps.

## Summary of Changes
The default native piano lacks the firmware's layer filter. With both opt-ins the median dry colour gap of the 81 solo piano programs is 0.0 dB (default 1.6), and the core's words equal the firmware's on all 189 layers. Both stay opt-in: D2026 conditions 1 and 5 are not met ([piano-filter-gap](../../docs/research/piano-filter-gap.md)).
