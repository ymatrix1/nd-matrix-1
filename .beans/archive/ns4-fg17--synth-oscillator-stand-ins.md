---
# ns4-fg17
title: 'Synth oscillators: SHAPE saw, WAVE bank and FM level are stand-ins'
status: completed
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-28T12:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): FM 25 programs, SHAPE saw 20, WAVE 12. Fallback waves: no factory program.

## Higher Goal
Every stored waveform plays its own sound by default.

## Acceptance Criteria
- [x] SHAPE saw and WAVE default paths decided
- [x] FM level and x checked against the firmware

## Out of Scope
Unison (ns4-om1b, ns4-dxud).

## Summary of Changes
[synth-osc-stand-ins](../../docs/research/synth-osc-stand-ins.md): `SHAPE` saw stays opt-in (`Leaky Stabs II` moves 6 dB from the LLE, follow-up `ns4-sawl`); `WAVE` is already default with the OS file and cannot be without it; FM `x` was verified by D1313a and the stage level by D1259, with three loud outlier programs recorded. No code change.
