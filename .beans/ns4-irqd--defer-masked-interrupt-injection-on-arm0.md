---
# ns4-irqd
title: 'ARM0: defer an interrupt injected while IRQs are masked'
status: in-progress
type: task
created_at: 2026-12-24T05:05:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
`Machine::inject_irq` runs the handler even with the CPSR I bit set; hardware would keep it pending. Under dense MIDI this happens on OS v1.66 and v1.68 (`docs/specs/arm0-runtime.md`), so `Arm0::tick` only warns (PR #1466). The handler can run inside a firmware critical section unnoticed.

## Higher Goal
An offline oracle whose interrupt timing does not break critical sections.

## Acceptance Criteria
- [x] A masked injection stays pending and runs when the guest unmasks IRQs (opt-in, `NS4_ARM_IRQ_DEFER=1`)
- [x] Digest changes measured and the goldens re-derived
- [ ] `irq_while_masked` then fails the tick, or is removed

## Out of Scope
A full interrupt controller model.

## Summary of Changes
Opt-in `Machine::irq_defer` (`machine/irq.rs`), default off. Digests measured with `lle_engine_run` on OS v1.66 and v1.68 (table in `docs/specs/arm0-runtime.md`). The `NS4_LLE_DIR` pins were not run: they need the Python-harness boot log, and the default did not change.

Left open: the default (owner's call), then re-deriving the pins and making `irq_while_masked` fail the tick; a `lle_engine_run` flag once #1456 is merged.

2026-12-26 sweep: left: re-derive the goldens with deferral, then make `irq_while_masked` fail the tick or remove it. D1549 is proposed and the default is off.

2026-12-26 (package W12): goldens re-derived with deferral on v1.66 and v1.68: all six scenarios bit identical, because none injects while masked (`docs/specs/arm0-runtime.md`). Criterion 3 waits for the owner's default flip (D1549): failing the tick on `irq_while_masked` with deferral off would stop dense MIDI runs that work today, and with deferral on the counter counts deferrals, not faults.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner.** Box 3 waits for the owner to flip deferral on (D1549, still proposed).

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Turn interrupt deferral on (D1549 proposed).
