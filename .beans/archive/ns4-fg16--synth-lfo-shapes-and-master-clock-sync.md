---
# ns4-fg16
title: 'Synth LFO: analytic shapes and no Master Clock sync by default'
status: completed
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T12:00:00Z
---

## Context
[Census](../../docs/research/feature-gap-census.md): LFO used on 105 programs, clock sync on 8. `synth_fw_lfo_gen` ports both and is off.

## Higher Goal
LFOs run as on the hardware.

## Acceptance Criteria
- [x] Compared with the LLE
- [x] `synth_fw_lfo_gen` default on, or the reason recorded

## Out of Scope
Vibrato.

## Summary of Changes
Completed by [D1678a](../../docs/decisions/D1678a-firmware-lfo-generator-by-default.md): `synth_fw_lfo_gen` is the default, compared with the LLE ([fw-lfo-gen-default](../../docs/research/fw-lfo-gen-default.md)), and the generator runs a synced program's division (test `a_synced_program_runs_its_division_only_with_the_switch`). The smoother rate stays ASSUMED.
