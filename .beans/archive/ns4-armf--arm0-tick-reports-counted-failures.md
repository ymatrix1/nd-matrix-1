---
# ns4-armf
title: 'ARM0 tick reports irq_unfinished, irq_while_masked and dropped_messages'
status: completed
type: task
created_at: 2026-12-24T04:00:00Z
updated_at: 2026-12-24T04:00:00Z
---

## Context
`Machine` counts these failures; nord-lle never read them, so a run went on with corrupted state.

## Higher Goal
An offline oracle that fails loudly.

## Acceptance Criteria
- [x] `Arm0::tick` returns an error when `irq_unfinished` or `dropped_messages` rises
- [x] `irq_while_masked` is reported as a warning (real firmware reaches it in ordinary runs)
- [x] Unit tests for each counter

## Out of Scope
Changing how the machine injects interrupts or caps messages.

## Summary of Changes
`nord-lle/src/arm_faults.rs`, one call in `Arm0::tick`, spec `arm0-runtime.md`.
