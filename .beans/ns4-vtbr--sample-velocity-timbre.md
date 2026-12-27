---
# ns4-vtbr
title: 'Sample layers: velocity changes the tone, as the sample style fields say'
status: todo
type: feature
priority: normal
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-27T03:30:00Z
---

## Context
The firmware filters a sample by velocity using its `\0sty` fields. The core sounds the same at velocity 30 and 127 on the horn and string samples tried ([collection-demos](../docs/research/collection-demos.md) s5.2).

## Higher Goal
Sample programs respond to touch like the instrument.

## Acceptance Criteria
- [ ] The `\0sty` velocity blend is ported and checked against the LLE with `--sample-sty`
- [ ] Before and after numbers over the factory programs that use a sample with these fields
- [ ] Default decision recorded (`docs/decisions/`)

## Out of Scope
Matching the vendor preview demos, whose program and velocity are unknown.

## Summary of Changes
