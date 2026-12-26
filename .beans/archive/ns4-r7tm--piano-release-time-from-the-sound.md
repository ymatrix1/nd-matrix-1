---
# ns4-r7tm
title: 'Piano release time from the sound codes'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

The piano release times are ASSUMED engine constants (feature-gap-census, Soft Release).

## Higher Goal

Piano release as the firmware plays it, behind a default-off switch.

## Acceptance Criteria

- [x] Law checked against the ARM
- [x] Opt-in with unit tests
- [x] Default render bit-identical

## Out of Scope

Shaped and ramp envelopes, half pedal, defaults.

## Summary of Changes

`--firmware-piano-release-time`; `docs/research/piano-release-time.md`; D1408.
