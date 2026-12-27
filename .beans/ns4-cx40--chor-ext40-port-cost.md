---
# ns4-cx40
title: 'CHOR ext40: cut the cost of the 40 bit register port, bit identical'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
`--chorus-ext40` closes the CHOR variation against the oracle but stayed opt-in partly for its CPU cost (audio-remaining row 6, [fx-chor5-ext40](../docs/research/fx-chor5-ext40.md)).

## Higher Goal
The exact path can be the default.

## Acceptance Criteria
- [x] Output bit identical to the previous port.
- [x] Before and after benchmark.
- [x] No added latency, thread, allocation or lock.

## Out of Scope
Changing the default (separate change); the f32 ports.

## Summary of Changes
Register conversions in `fx/fw_pe40.rs` are bit moves instead of `powi` and branches, and the two-lane operations are inlined. New `ns4 bench` scenarios `worst-fw-chorus-var` and `worst-fw-chorus-exact`.
