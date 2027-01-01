---
# ns4-dl9q
title: Delay line and organ ping-pong against the LLE
status: in-progress
type: task
priority: normal
created_at: 2026-12-31T00:00:00Z
updated_at: 2027-01-01T00:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): `fx.delay.line` (155 programs), `fx.delay.analog` and `fx.delay.ping_pong` were opt-in.

## Higher Goal
Delays behave as the firmware makes them.

## Acceptance Criteria
- [x] `delay_line` compared with the LLE by a committed check (`tools/lle_delay_line.py`, [fx-delay-line](../docs/research/fx-delay-line.md) s6)
- [x] Default, or the failing D2026 condition recorded
- [x] Owner decision on the assumed scale (approved 2027-01-01, [D2150](../docs/decisions/D2150-delay-line-and-analog-mode-defaults.md))

## Out of Scope
Feedback effects (`ns4-7wqd`), GUI.

## Summary of Changes
`delay_line` and `delay_analog_fw` are the default with `--legacy-delay-line` and `--legacy-delay-analog`: 23 of 54 programs closer to the LLE, none farther by more than 0.5 dB. Organ ping-pong stays opt-in.
