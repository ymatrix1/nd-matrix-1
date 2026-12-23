---
# ns4-w2tq
title: 'Piano slew: multiplier ties and the rounding / cents terms of the rate law'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
---

## Context

`audio-remaining` row 12: 1 LSB differences on some SMP slew multipliers and two ASSUMED terms of the rate law (ns4-gf6r).

## Higher Goal

The opt-in SMP slew equal to the firmware.

## Acceptance Criteria

- [x] Ties settled against the oracle cases, with exact-equality tests
- [x] Rate law settled against the ARM, with a unit test
- [x] Default render bit-identical

## Out of Scope

The loop rate word, the slew default, the absolute level.

## Summary of Changes

Nearest-even rounding in `ext40.rs`; rate word from the stroke record table (`npno_level/rate_table.rs`); D1383.
