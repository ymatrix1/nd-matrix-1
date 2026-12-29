---
# ns4-pgan
title: 'Pedal GAIN: firmware multiplies the sample by (64 + g) / 64, the engine by 1 to 10'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-27T00:00:00Z
---

## Context
`docs/research/panel-analog-inputs.md` s8: GAIN menu 1 to 10 is `g` 0 to 9 in the firmware and reaches at most 73/64. `engine/pedals.rs` applies `value * gain`. Gain 1 (default) is the identity in both.

## Higher Goal
GAIN behaves like the instrument.

## Acceptance Criteria
- [x] Decide whether the firmware law replaces the engine law for non-default gains or is opt-in
- [x] Port with tests and spec

## Out of Scope
Pedal types.

## Summary of Changes

The firmware factor `(64 + g) / 64` replaces the 1 to 10 times law on both pedals, default on; `--legacy-pedal-gain` restores the former one. Gain 1 is unchanged. The reference sample and the SP-2 sample direction stay ASSUMED.
