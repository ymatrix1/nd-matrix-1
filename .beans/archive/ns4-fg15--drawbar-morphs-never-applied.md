---
# ns4-fg15
title: 'Organ drawbar morphs are decoded and never applied'
status: completed
type: bug
priority: low
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Note](../../docs/research/file-feature-gaps.md): no factory program uses them; user programs can. No engine reader of `drawbars_a_morph`.

## Higher Goal
Wheel, aftertouch and pedal move the drawbars.

## Acceptance Criteria
- [x] Morph applied to both organ layers, with tests (#1919, `engine/organ_morph.rs` tests)

## Out of Scope
Other morph destinations.

## Summary of Changes
None yet.

Triage 2026-12-29 (main `48c07c6b`): Delivered by #1919: `the_wheel_moves_the_drawbar_only_with_the_switch` and `a_program_brings_its_depths_and_stores_them_back`. It plays only with `--organ-drawbar-morph` (D1919): by default the drawbars do not move.
