---
# ns4-s2pn
title: 'LLE: serve a second piano file to the SMP (layer B)'
status: completed
type: task
priority: normal
created_at: 2026-12-29T19:00:00Z
updated_at: 2026-12-31T21:30:00Z
parent: ns4-lle1
---

## Context
`LleEngine::bind_smp` takes one `.npno` and `SmpRefill` watches its strokes only ([lle-smp-refill-real-data](../../docs/research/lle-smp-refill-real-data.md)). A program with another piano on layer B has no flash for that file.

## Higher Goal
Two-piano programs play both pianos in the LLE.

## Acceptance Criteria
- [x] Measure a two-piano factory program: which descriptors the second file sends and what the SMP reads
- [x] Serve both files, each at its own directory index

## Out of Scope
Real time.

## Summary of Changes

`rec[-11]` is the `u16` at offset `0xA4` of the served device header, so both files had the same index. Each served piano now gets its own, the SMP flash holds several files, `lle_engine_run --npno-second` and `lle_full_census` pass both. 33 of 34 two-piano factory programs place both files; the other sends no descriptor. Real data check: 88,576 words, 0 different ([lle-smp-second-piano](../../docs/research/lle-smp-second-piano.md)). Not covered: the golden `Replay` serves one file.

