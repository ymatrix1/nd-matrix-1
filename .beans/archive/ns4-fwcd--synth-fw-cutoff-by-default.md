---
# ns4-fwcd
title: Make the firmware filter cutoff path the default
status: completed
type: task
priority: high
created_at: 2027-01-01T16:00:00Z
updated_at: 2027-01-01T21:00:00Z
parent: ns4-lle1
---

## Context
`synth.filter.cutoff` and `.env_amount` used fitted factors; the firmware path was opt-in ([synth-filter-gaps](../../docs/research/synth-filter-gaps.md)).

## Higher Goal
The default synth filter sounds like the firmware.

## Acceptance Criteria
- [x] Default on with a legacy opt-out, decision [D2160](../../docs/decisions/D2160-synth-fw-cutoff-default.md)
- [x] LLE, program sweep and `render_hash` before and after; 17 clips recorded as not run
- [x] Every program further from the LLE listed with what is known

## Out of Scope
Fixing causes outside the cutoff port (LFO phase, stage rate, Filter Drive on FM, unexplained WAVE layers); GUI changes.

## Summary of Changes
[synth-fw-cutoff-default](../../docs/research/synth-fw-cutoff-default.md).
