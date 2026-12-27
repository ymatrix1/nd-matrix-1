---
# ns4-fg18
title: 'Sample layers: vibrato, glide, legato pitch and real Unison are off by default'
status: todo
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-27T12:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): Unison 17 programs, vibrato 14, glide 1, legato 1. All need `sample_pitch_fw`.

## Higher Goal
Sample layers respond to pitch controls.

## Acceptance Criteria
- [ ] `sample_pitch_fw` default on, or these four work without it

## Out of Scope
Zone pitch and tune (ns4-xndm).

## Summary of Changes
2026-12-27: vibrato, glide and legato pitch are default since [D1769](../docs/decisions/D1769-firmware-sample-pitch-and-loop-default.md). Left: Unison on neighbouring zones (`--sample-unison-fw`), opt-in because its output side, slot fade and read position are ASSUMED (OQ80).
