---
# ns4-fafi
title: 'The 1 ms fade-in of a Fast Atk sample note (DM 0x92439)'
status: completed
type: task
priority: low
created_at: 2026-12-24T14:00:00Z
updated_at: 2026-12-25T18:15:00Z
parent: ns4-lle1
---

## Context
Under Fast Atk the ARM sends `1.0` to the SY voice word `DM(0x92439)`. What it does was not decoded (`synth-sample-loop-words.md`).

## Higher Goal
The native core does what the firmware does on the sample path.

## Acceptance Criteria
- [x] The word's effect read from the SY routine and checked on the LLE under each `kSmpDynamic`
- [x] Ported under `--sample-pitch fw`, default render unchanged, with tests

## Out of Scope
Mono / Legato zone changes, default flip.

## Summary of Changes
`synth/sample_fade_in.rs`, `tools/sample_fade_check.py`, [synth-sample-fast-fade](../../docs/research/synth-sample-fast-fade.md).
