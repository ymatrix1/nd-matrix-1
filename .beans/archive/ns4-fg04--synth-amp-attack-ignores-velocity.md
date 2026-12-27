---
# ns4-fg04
title: 'Synth: the default amp envelope puts no velocity on the attack'
status: scrapped
type: bug
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T12:00:00Z
---

## Context
[Census](../../docs/research/feature-gap-census.md): 289 programs sound a synth layer. `synth_fw_adr_law` ports it and is off (D1380).

## Higher Goal
Synth attacks follow velocity as the firmware does.

## Acceptance Criteria
- [ ] Default render matches the firmware attack at three velocities
- [ ] `synth_fw_adr_law` default on, or the reason recorded

## Out of Scope
Filter envelope depth (ns4-o000).

## Summary of Changes
Scrapped 2026-12-27: not a gap. The full ARM plus SHARC machine reads the same amp attack at velocity 127 and 20 on 18 programs ([synth-amp-env-lle](../../docs/research/synth-amp-env-lle.md), test `default_amp_chain_equals_the_full_machine_reading`). `--synth-fw-adr-law` would move away from it and stays off. Sample and FM layers were not compared; the census row now covers only those.
