---
# ns4-k7qe
title: 'Synth oscillator level by wave against the LLE'
status: completed
type: task
priority: normal
created_at: 2026-12-23T18:30:00Z
updated_at: 2026-12-23T18:30:00Z
parent: ns4-lle1
---

## Context
A user recording of their own program balanced a PURE square layer and a MULTI layer very differently from the native engine. The gain rows of `synth/p_table.rs` are EMPIRICAL fits.

## Higher Goal
Layer levels follow the firmware.

## Acceptance Criteria
- [x] Level of each ANALOG wave measured against full-sound LLE renders, with a repeatable tool.
- [x] Opt-in that plays the measured levels, with unit tests; default render unchanged.
- [x] Research note, spec and decision updated.

## Out of Scope
Default flip (owner); sample, wavetable and FM rows.

## Summary of Changes
`--synth-p lle` (`synth/p_lle.rs`), `synth_wave_variants`, `tools/synth_osc_level_lle.py`, [synth-osc-level-lle](../../docs/research/synth-osc-level-lle.md).
