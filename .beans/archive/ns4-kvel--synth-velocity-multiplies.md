---
# ns4-kvel
title: 'Synth velocity: the multiplies of V and F, and kOscEnvVel'
status: completed
type: task
priority: normal
created_at: 2026-12-23T06:00:00Z
updated_at: 2026-12-23T06:00:00Z
---

## Context

`docs/research/synth-velocity.md` left the multiply of `V` in the voice ASSUMED and said the
`kOscEnvVel` law was not isolated.

## Higher Goal

The native core should match the firmware.

## Acceptance Criteria

- [x] `V`: where it multiplies, checked on the SHARC oracle with a real program recall.
- [x] `kOscEnvVel`: law on both destinations.
- [x] A default-off switch for what the native core did differently, with tests.
- [x] Spec, research note, decision record, ROADMAP.

## Out of Scope

- Flipping the default. The Osc Ctrl depth and sustain laws of the oscillator envelope.

## Summary of Changes

- `V` is a linear gain after the filter and `F` scales the filter envelope depth: both VERIFIED,
  the native core already did this.
- `kOscEnvVel` is `G / 128` on both destinations. New `--synth-osc-ctrl-env-velocity`.
- `tools/synth_velocity_apply.py` reproduces the measurements.
