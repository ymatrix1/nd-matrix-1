---
# ns4-fg03
title: 'Piano FX: insert level and reverb routine differ from the firmware by default'
status: todo
type: task
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[Census](../docs/research/feature-gap-census.md): piano inserts hear about 9 dB under the firmware level (108 programs, D1621); piano reverb runs the shared routine (159, D1725).

## Higher Goal
Piano effects react as on the hardware.

## Acceptance Criteria
- [ ] Envelope wah question of D1621 closed
- [ ] `piano_fx1_front` and `reverb_piano_routine` default on, or the reason recorded

## Out of Scope
Reverb dry/wet law (ns4-ubmo).

## Summary of Changes
None yet.

## Triage 2026-12-29

State at main `48c07c6b`: partial. D1621 envelope wah question still open.
