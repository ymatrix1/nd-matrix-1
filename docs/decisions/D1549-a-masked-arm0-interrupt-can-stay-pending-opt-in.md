### D1549. A masked ARM0 interrupt can stay pending until the unmask (opt-in)

- **Status:** proposed.
- **Decided by:** task `ns4-irqd`; the default is open for the owner.
- **Context:** `Machine::inject_irq` runs the handler with the CPSR I bit set, as the Python harness does, so it can run inside a firmware critical section. Dense MIDI reaches this on OS v1.66 and v1.68.
- **Decision:** `Machine::irq_defer` (`NS4_ARM_IRQ_DEFER=1`, default off) keeps a masked injection pending, one bit per source, and `Machine::run` delivers it before the first unmasked instruction, lowest number first (ASSUMED).
- **Why:** The hardware holds the interrupt. It changes oracle digests in runs with masked injections (measured in [arm0-runtime](../specs/arm0-runtime.md)), so it starts opt-in. Runs with none are bit identical.
- **Alternatives:** Default on now (moves digests before the owner has seen the difference); delay to the next tick boundary (not when the guest unmasks); a full AINTC model (not needed for two sources).
- **Impact:** `nord-arm/machine/irq.rs` and the run loop. Test: `a_masked_interrupt_waits_for_the_unmask_when_asked`.
