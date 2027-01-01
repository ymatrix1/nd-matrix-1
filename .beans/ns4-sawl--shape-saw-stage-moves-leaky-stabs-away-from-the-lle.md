---
# ns4-sawl
title: 'SHAPE saw stage moves Leaky Stabs II about 6 dB away from the LLE'
status: in-progress
type: task
priority: normal
created_at: 2026-12-28T12:00:00Z
updated_at: 2026-12-29T01:30:00Z
---

## Context
[synth-osc-stand-ins](../docs/research/synth-osc-stand-ins.md) s1: with `--synth-fw-shape`, `Leaky Stabs II` goes from 0.1 to -6.1 dB level and 3.0 to 8.1 dB colour against the LLE. It blocks the default.

## Higher Goal
`SHAPE` saw plays its own stage by default.

## Acceptance Criteria
- [x] Cause found (stage, unison lanes or level)
- [ ] Default decided again

## Out of Scope
WAVE and FM.

## Summary of Changes

Cause: the native osc envelope attack took about 7 times the displayed time, so the envelope held the Shape saw near its octave. Unison lanes and level are not involved. Ported as `--synth-osc-env-linear-attack` (opt-in); with it `Leaky Stabs II` reads -1.5 / 2.9 dB under `--synth-fw-shape` ([synth-osc-env-attack](../docs/research/synth-osc-env-attack.md)).

Left: the default decision. It needs the D22 hardware clips.

## 2027-01-01
Remeasured on `main` over the 14 programs the two switches change ([synth-osc-env-attack](../docs/research/synth-osc-env-attack.md) s5). Both stay opt-in: `FM Harpies` colour gets 1.3 dB worse (not explained, FM layer), `Hybrid Strings 2` level 1.2 dB further, the `Leaky Stabs II` guard clip was not run.

