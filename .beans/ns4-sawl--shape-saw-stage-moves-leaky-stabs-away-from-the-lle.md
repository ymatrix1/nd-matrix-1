---
# ns4-sawl
title: 'SHAPE saw stage moves Leaky Stabs II about 6 dB away from the LLE'
status: todo
type: task
priority: normal
created_at: 2026-12-28T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[synth-osc-stand-ins](../docs/research/synth-osc-stand-ins.md) s1: with `--synth-fw-shape`, `Leaky Stabs II` goes from 0.1 to -6.1 dB level and 3.0 to 8.1 dB colour against the LLE. It blocks the default.

## Higher Goal
`SHAPE` saw plays its own stage by default.

## Acceptance Criteria
- [ ] Cause found (stage, unison lanes or level)
- [ ] Default decided again

## Out of Scope
WAVE and FM.

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: not started. Why --synth-fw-shape moves Leaky Stabs II about 6 dB.
