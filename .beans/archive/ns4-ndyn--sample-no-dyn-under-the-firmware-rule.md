---
# ns4-ndyn
title: 'SAMPLES No Dyn under the firmware rule (WP7 b)'
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:45:00Z
updated_at: 2026-12-24T00:45:00Z
---

## Context
The engine's No Dyn plays every sample note as velocity 100 (ASSUMED, OQ78), and reads stored `kSmpDynamic` 3 as No Dyn plus Fast Atk.

## Higher Goal
The native core does what the firmware does.

## Acceptance Criteria
- [x] Find the DSP reader of the No Dyn word and what it changes
- [x] Reproducible LLE check for the four stored values (`tools/sample_dyn_check.py`)
- [x] Under `--sample-pitch fw`: amp and filter velocity follow the key; stored 3 picks its zone by the key; default unchanged

## Out of Scope
Zone choice under No Dyn on multi velocity samples (not settled); a model of the `\0sty` fields No Dyn changes; panel labels of the stored values; flipping a default.

## Summary of Changes
`synth/sample_dyn.rs`, `synth/voice_alloc.rs`, `tools/sample_dyn_check.py`, `docs/research/sample-style-chunk.md`, spec, OQ77/OQ78, ROADMAP.
