---
# ns4-pgan
title: 'Pedal GAIN: firmware multiplies the sample by (64 + g) / 64, the engine by 1 to 10'
status: todo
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
- [ ] Decide whether the firmware law replaces the engine law for non-default gains or is opt-in
- [ ] Port with tests and spec

## Out of Scope
Pedal types.
