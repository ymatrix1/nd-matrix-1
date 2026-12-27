---
# ns4-vtbr
title: 'Sample layers: velocity changes the tone, as the sample style fields say'
status: completed
type: feature
priority: normal
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-27T16:00:00Z
---

## Context
The firmware filters a sample by velocity using its `\0sty` fields. The core sounds the same at velocity 30 and 127 on the horn and string samples tried ([collection-demos](../docs/research/collection-demos.md) s5.2).

## Higher Goal
Sample programs respond to touch like the instrument.

## Acceptance Criteria
- [x] The `\0sty` velocity blend is ported and checked against the LLE with `--sample-sty`
- [x] Before and after numbers over the factory programs that use a sample with these fields
- [x] Default decision recorded (`docs/decisions/`)

## Out of Scope
Matching the vendor preview demos, whose program and velocity are unknown.

## Summary of Changes

`synth/sample_vel/` plays the velocity low-pass the DSP picks from `sty` byte `+4` and tunes from bytes `+85..+87`, on by default with an OS update file (`--sample-vel-filter off`). Coefficients are bit exact with the LLE for the 114 filtered factory samples; over the 63 factory programs that use one, the median gap to the LLE in how much the 4.5 to 18 kHz level moves with velocity falls from 17.8 to 2.0 dB ([sample-vel-filter](../docs/research/sample-vel-filter.md)). No hardware recording was compared.
