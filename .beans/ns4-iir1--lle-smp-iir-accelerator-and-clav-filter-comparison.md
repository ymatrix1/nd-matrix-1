---
# ns4-iir1
title: 'LLE: sample DSP IIR accelerator, Clav filter compared with the native one'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context
The piano rocker filters run on the sample DSP's IIR accelerator, which the LLE did not model, so the native port had no audio comparison (`docs/research/piano-timbre-gain.md` s7).

## Higher Goal
The native core matches the firmware, with the LLE as oracle.

## Acceptance Criteria
- [x] The LLE runs the accelerator, with tests
- [x] A piano note with a filter mode is compared between LLE and native with numbers in `docs/research`
- [x] What is not proven is tagged ASSUMED

## Out of Scope
Porting filters in `crates/nord-core/src/piano/` (another session), synth envelope, LFO and shapes, default changes.

## Summary of Changes
`core/periph/iir_accel.rs` (opt-in `NS4_LLE_IIR_ACCEL=1`), filtered SMP tap, scheduled DSP messages in the golden harness, `piano_filter_native`, `tools/smp_iir_compare.py`, `docs/research/smp-iir-accelerator.md`.
