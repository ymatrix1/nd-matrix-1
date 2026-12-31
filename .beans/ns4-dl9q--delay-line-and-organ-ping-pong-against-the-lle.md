---
# ns4-dl9q
title: Delay line and organ ping-pong against the LLE
status: in-progress
type: task
priority: normal
created_at: 2026-12-31T00:00:00Z
updated_at: 2026-12-31T00:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): `fx.delay.line` (155 programs) and `fx.delay.ping_pong` are opt-in.

## Higher Goal
Delays behave as the firmware makes them.

## Acceptance Criteria
- [x] `delay_line` compared with the LLE by a committed check (`tools/lle_delay_line.py`, [fx-delay-line](../docs/research/fx-delay-line.md) s6)
- [x] Default, or the failing D2026 condition recorded (opt-in: assumed bus scale, [D2150](../docs/decisions/D2150-delay-line-and-organ-ping-pong-stay-opt-in.md))
- [ ] Owner decision on the assumed scale

## Out of Scope
Feedback effects (`ns4-7wqd`), the Analog model (D2119), GUI.

## Summary of Changes
14 of 54 programs closer with `delay_line`, 1 farther until the Analog model is on. No default change. Organ ping-pong has no factory program to judge and no ARM proof.
