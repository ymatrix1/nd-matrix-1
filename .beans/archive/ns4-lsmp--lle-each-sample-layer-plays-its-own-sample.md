---
# ns4-lsmp
title: 'LLE: each sample layer plays its own sample; attribute the 9 to 18 kHz gap'
status: completed
type: task
priority: normal
created_at: 2026-12-25T00:00:00Z
updated_at: 2026-12-25T00:00:00Z
parent: ns4-lle1
---

## Context
`lle_engine_run` bound one multisample to every SAMPLE layer, and [native-vs-lle-full-sound](../../docs/research/native-vs-lle-full-sound.md) s3 had the native core about 26 dB under the LLE at 9 to 18 kHz with no cause.

## Higher Goal
The LLE is a usable oracle for the native core (`ns4-lle1`).

## Acceptance Criteria
- [x] Each sample layer plays its own sample at its own pitch
- [x] The 9 to 18 kHz gap is attributed, with what stays open written down
- [x] No default change and no tuned constant

## Out of Scope
Ring loops, Scene II layers, the SMP timing, synth source differences (`ns4-fsy1`).

## Summary of Changes
`--sample-layer`, per-layer bind, ring stroke chosen by the voice's stream address ([sample-pitch-census](../../docs/research/sample-pitch-census.md) s11). 9 to 18 kHz: mostly two harness faults already fixed; see the full-sound note s8.
