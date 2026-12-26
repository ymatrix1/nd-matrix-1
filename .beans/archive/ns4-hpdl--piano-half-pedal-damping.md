---
# ns4-hpdl
title: 'Piano half pedal damping from the firmware'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

## Context

A release under a half pedal plays a fixed 180 ms (ASSUMED); the ARM writes a decay per sound and voice.

## Higher Goal

The half pedal as the firmware damps it.

## Acceptance Criteria

- [x] Law found and checked on the ARM
- [x] Opt-in port with unit tests
- [x] Default render bit-identical

## Out of Scope

The key-up level after a half pedal with Soft Release on; the jack's half pedal band; default flips.

## Summary of Changes

D1484, `piano/half_pedal.rs`, `--firmware-piano-half-pedal`, `tools/arm_piano_half_pedal.py`, `docs/research/piano-half-pedal.md`.
