---
# ns4-lsrp
title: 'Leslie rotor update period: 252 ticks, not 240'
status: completed
type: bug
created_at: 2026-12-26T04:30:00Z
updated_at: 2026-12-26T04:30:00Z
---

## Context
The port updated the rotor every 240 ARM ticks. The firmware's list walker runs that entry every 252.

## Higher Goal
Rotor ramps match the firmware and the hardware.

## Acceptance Criteria
- [x] Period shown from the walker code and an LLE run
- [x] `rotor_arm` uses 252 ticks, tests updated
- [x] Spec, notes and a decision updated

## Out of Scope
- Other timer entries of the same list
- The CC 108 value law (continuous speed in the firmware)

## Summary of Changes
`UPDATE_TICKS` is derived from the period word, the walk rate and the list length.
