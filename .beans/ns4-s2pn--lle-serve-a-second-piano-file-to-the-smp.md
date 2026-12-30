---
# ns4-s2pn
title: 'LLE: serve a second piano file to the SMP (layer B)'
status: todo
type: task
priority: normal
created_at: 2026-12-29T19:00:00Z
updated_at: 2026-12-29T19:00:00Z
parent: ns4-lle1
---

## Context
`LleEngine::bind_smp` takes one `.npno` and `SmpRefill` watches its strokes only ([lle-smp-refill-real-data](../docs/research/lle-smp-refill-real-data.md)). A program with another piano on layer B has no flash for that file.

## Higher Goal
Two-piano programs play both pianos in the LLE.

## Acceptance Criteria
- [ ] Measure a two-piano factory program: which descriptors the second file sends and what the SMP reads
- [ ] Serve both files, each at its own directory index

## Out of Scope
Real time.
