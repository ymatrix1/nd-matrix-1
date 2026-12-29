---
# ns4-fg07
title: 'Program GLOBAL Compressor / Delay / Reverb flags are ignored by default'
status: completed
type: task
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-28T23:50:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): 45 programs store a flag; `--program-fx-global` applies it, with about no audible difference measured ([program-globals](../docs/research/program-globals.md)).

## Higher Goal
Panel state and FX routing match the stored program.

## Acceptance Criteria
- [x] Flags applied by default, or the reason recorded

## Out of Scope
Panel LEDs (ns4-6c08).

## Summary of Changes
Reason recorded, default unchanged ([D1983](../../docs/decisions/D1983-program-global-flags-stay-opt-in.md)): Reverb GLOBAL moves the native render far from the per-layer one ([program-globals](../../docs/research/program-globals.md) s6), against the LLE reading. Follow-up: trace why before any flip.
