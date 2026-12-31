//! ARM0 failures that [`Machine`] only counts and the run would otherwise swallow. A handler
//! abandoned at its cap or a DSP message dropped at the cap fails the tick. An interrupt injected
//! over a masked CPU only warns: the real firmware reaches it in ordinary runs (OS v1.66 and v1.68
//! under dense MIDI), so it is a gap of the injection model, not a broken run. A handler that only
//! returned once the tick word was let run (`Machine::irq_time_resumed`) warns each time, with the
//! total: the run goes on, on a modelled clock.

use nord_arm::machine::Machine;

/// The reported counters, as last reported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ArmFaults {
    irq_unfinished: u64,
    irq_while_masked: u64,
    irq_time_resumed: u64,
    dropped_messages: u64,
    /// The masked-injection warning was given (it is given once).
    warned: bool,
}

impl ArmFaults {
    /// The starting point for a booted machine: the interrupts of the boot are not reported, a
    /// DSP message the boot dropped is (the engine never gets it).
    pub(crate) fn after_boot(m: &Machine) -> Self {
        Self {
            irq_unfinished: m.irq_unfinished,
            irq_while_masked: m.irq_while_masked,
            irq_time_resumed: m.irq_time_resumed,
            dropped_messages: 0,
            warned: false,
        }
    }

    /// An error naming each fatal counter that rose since the last report (each rise is reported
    /// once), else the warnings due: resumed handlers, and the first masked injection.
    pub(crate) fn check(&mut self, m: &Machine) -> Result<Option<String>, String> {
        let mut rose = Vec::new();
        let unfinished = m.irq_unfinished.saturating_sub(self.irq_unfinished);
        if unfinished > 0 {
            rose.push(format!(
                "irq_unfinished +{unfinished} (interrupt handlers abandoned at their instruction cap)"
            ));
        }
        let dropped = m.bus.dropped_messages.saturating_sub(self.dropped_messages);
        if dropped > 0 {
            rose.push(format!(
                "dropped_messages +{dropped} (DSP messages dropped at the message cap)"
            ));
        }
        self.irq_unfinished = m.irq_unfinished;
        self.dropped_messages = m.bus.dropped_messages;
        if !rose.is_empty() {
            return Err(format!("ARM0 failed: {}", rose.join(", ")));
        }
        // left unreported, so that a later check without the request still warns
        if m.quiet_warnings {
            return Ok(None);
        }
        let mut warnings = Vec::new();
        if m.irq_time_resumed > self.irq_time_resumed {
            self.irq_time_resumed = m.irq_time_resumed;
            warnings.push(format!(
                "ARM0 warning: irq_time_resumed {} (a handler waited on the frozen tick word and \
                 was resumed with it counting)",
                m.irq_time_resumed
            ));
        }
        if !self.warned && m.irq_while_masked > self.irq_while_masked {
            self.warned = true;
            warnings.push(
                "ARM0 warning: irq_while_masked (an interrupt was injected while the CPU had IRQs \
                 masked; further ones are only counted)"
                    .into(),
            );
        }
        Ok((!warnings.is_empty()).then(|| warnings.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm::{Arm0, ArmHost};
    use nord_arm::machine::boot::TIMER_IRQ;

    const CODE: u32 = 0xC000_0000;
    const HANDLER: u32 = 0xC000_0100;

    /// `b .` as the main line, `handler` as the timer interrupt handler.
    fn arm(handler: u32) -> Arm0 {
        let mut m = Machine::new();
        m.bus.mem.write32(CODE, 0xEAFF_FFFE);
        m.bus.mem.write32(HANDLER, handler);
        m.bus
            .mem
            .write32(m.layout.irq_table + 4 * TIMER_IRQ, HANDLER);
        m.cpu.r[15] = CODE;
        m.cpu.irq_off = false;
        let mut a = Arm0::from_booted(m, 0);
        a.tick_insns = 1_000;
        a
    }

    const BX_LR: u32 = 0xE12F_FF1E;

    #[test]
    fn a_clean_tick_reports_nothing() {
        assert_eq!(arm(BX_LR).tick(), Ok(()));
    }

    #[test]
    fn a_handler_that_never_returns_fails_the_tick() {
        let e = arm(0xEAFF_FFFE).tick().unwrap_err();
        assert!(e.contains("irq_unfinished +1"), "{e}");
    }

    #[test]
    fn a_dropped_message_fails_the_tick_once() {
        let mut a = arm(BX_LR);
        a.machine.bus.dropped_messages += 2;
        let e = a.tick().unwrap_err();
        assert!(e.contains("dropped_messages +2"), "{e}");
        assert_eq!(a.tick(), Ok(()), "reported once");
    }

    #[test]
    fn a_masked_injection_warns_once_and_does_not_fail_the_tick() {
        let mut a = arm(BX_LR);
        a.machine.cpu.irq_off = true;
        assert_eq!(a.tick(), Ok(()));
        assert_eq!(a.machine.irq_while_masked, 1);
        let mut m = Machine::new();
        let mut faults = ArmFaults::after_boot(&m);
        m.irq_while_masked = 1;
        let w = faults.check(&m).unwrap().expect("first one warns");
        assert!(w.contains("irq_while_masked"), "{w}");
        m.irq_while_masked = 2;
        assert_eq!(faults.check(&m), Ok(None));
    }

    #[test]
    fn a_resumed_handler_warns_each_time_with_the_total_and_does_not_fail() {
        let mut m = Machine::new();
        let mut faults = ArmFaults::after_boot(&m);
        for total in [1, 2] {
            m.irq_time_resumed = total;
            let w = faults.check(&m).unwrap().expect("warns");
            assert!(w.contains(&format!("irq_time_resumed {total} ")), "{w}");
            assert_eq!(faults.check(&m), Ok(None));
        }
        assert_eq!(ArmFaults::after_boot(&m).check(&m), Ok(None), "boot ones");
    }

    #[test]
    fn a_quiet_machine_gets_no_text_and_is_warned_once_it_is_not() {
        let mut m = Machine::new();
        let mut faults = ArmFaults::after_boot(&m);
        (m.quiet_warnings, m.irq_time_resumed, m.irq_while_masked) = (true, 1, 1);
        assert_eq!(faults.check(&m), Ok(None));
        m.bus.dropped_messages = 1;
        assert!(faults.check(&m).is_err(), "a fatal counter still fails");
        m.quiet_warnings = false;
        let w = faults.check(&m).unwrap().expect("both are due");
        assert!(
            w.contains("irq_time_resumed 1 ") && w.contains("irq_while_masked"),
            "{w}"
        );
    }

    #[test]
    fn the_boot_interrupts_are_not_reported_but_boot_drops_are() {
        let mut m = Machine::new();
        (m.irq_unfinished, m.irq_while_masked) = (3, 4);
        assert_eq!(ArmFaults::after_boot(&m).check(&m), Ok(None));
        m.bus.dropped_messages = 1;
        let e = ArmFaults::after_boot(&m).check(&m).unwrap_err();
        assert!(
            e.contains("dropped_messages +1") && !e.contains("irq"),
            "{e}"
        );
    }
}
