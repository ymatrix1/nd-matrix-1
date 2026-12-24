---
# ns4-irqd
title: 'ARM0: defer an interrupt injected while IRQs are masked'
status: todo
type: task
created_at: 2026-12-24T05:05:00Z
updated_at: 2026-12-24T05:05:00Z
---

## Context
`Machine::inject_irq` runs the handler even with the CPSR I bit set; hardware would keep it pending. Under dense MIDI this happens on OS v1.66 and v1.68 (`docs/specs/arm0-runtime.md`), so `Arm0::tick` only warns (PR #1466). The handler can run inside a firmware critical section unnoticed.

## Higher Goal
An offline oracle whose interrupt timing does not break critical sections.

## Acceptance Criteria
- [ ] A masked injection stays pending and runs when the guest unmasks IRQs
- [ ] Digest changes measured and the goldens re-derived
- [ ] `irq_while_masked` then fails the tick, or is removed

## Out of Scope
A full interrupt controller model.

## Summary of Changes
Not started.
