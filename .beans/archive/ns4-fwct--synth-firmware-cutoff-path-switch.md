---
# ns4-fwct
title: 'Synth: firmware filter cutoff path as one opt-in switch'
status: completed
type: task
priority: normal
created_at: 2026-12-23T05:00:00Z
updated_at: 2026-12-23T05:00:00Z
parent: ns4-lle1
---

## Context
The default strip chain reaches the filter cutoff through the idle ramp and fitted row and type factors ([synth-fw-cutoff](../../docs/research/synth-fw-cutoff.md)).

## Higher Goal
The native synth filter opens like the firmware.

## Acceptance Criteria
- [x] Inventory of the empirical and assumed parts per filter type.
- [x] `--synth-fw-cutoff`, default off, static corner checked against the LLE.
- [x] Default `render_hash` unchanged.
- [x] D22 clip guard with and without `--synth-settled-rates`: fails (+0.691), stays opt-in.

## Out of Scope
Default flip, envelope rate tables, stage models.

## Summary of Changes
New switch, LLE CSV, research note, spec paragraph, three validation variants.
