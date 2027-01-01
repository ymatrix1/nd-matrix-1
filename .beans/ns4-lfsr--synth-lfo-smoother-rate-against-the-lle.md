---
# ns4-lfsr
title: 'Synth LFO smoother rate against the LLE'
status: completed
type: task
priority: normal
created_at: 2027-01-01T20:45:00Z
updated_at: 2027-01-01T20:45:00Z
---

## Context
The census listed `synth.lfo.smoother` as assumed: the rate of the ORG core 2 smoother had not been measured.

## Higher Goal
The native synth matches the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] Rate measured on the LLE for both lanes of the three layers
- [x] Core compared (it already uses the rate)

## Out of Scope
Hardware measurement. The Master Clock beat count of synced LFOs (`CLOCK_BEATS`, ASSUMED).

## Summary of Changes
`tools/lle_lfo_smoother_rate.py`, [synth-lfo-smoother-rate](../docs/research/synth-lfo-smoother-rate.md), `PASS_RATE_HZ` retagged and pinned by a test, census row removed.
