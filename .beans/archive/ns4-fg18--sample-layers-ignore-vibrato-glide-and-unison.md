---
# ns4-fg18
title: 'Sample layers: vibrato, glide, legato pitch and real Unison are off by default'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../../docs/research/feature-gap-census.md): Unison 17 programs, vibrato 14, glide 1, legato 1. All need `sample_pitch_fw`.

## Higher Goal
Sample layers respond to pitch controls.

## Acceptance Criteria
- [x] `sample_pitch_fw` default on, or these four work without it (#1769, D1769)

## Out of Scope
Zone pitch and tune (ns4-xndm).

## Summary of Changes
2026-12-27: vibrato, glide and legato pitch are default since [D1769](../../docs/decisions/D1769-firmware-sample-pitch-and-loop-default.md). Left: Unison on neighbouring zones (`--sample-unison-fw`), opt-in because its output side, slot fade and read position are ASSUMED (OQ80).

Triage 2026-12-29 (main `48c07c6b`): Delivered by #1769: `firmware_pitch_law_is_on_by_default_and_near_native_at_the_root_key`. Vibrato, glide and legato pitch are on by default. Unison on neighbouring zones stays opt-in (`--sample-unison-fw`, D1769, OQ80).
