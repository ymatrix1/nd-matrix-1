//! Interrupt injection (`tools/arm_steady.py::inject_irq`) and, opt-in, masked interrupts kept
//! pending until the guest unmasks them (`ns4-irqd`).

use super::{Machine, Stop, SENTINEL};
use crate::cpu::Bus;

/// ASSUMED: the value is `max_insns` of `tools/arm_steady.py::call_preserving`, which its
/// `inject_irq` uses. Not shown to be enough for every handler: the hardware has no such cap;
/// a handler that needs more is counted in `irq_unfinished`. Instruction cap of one injected
/// handler, and of its resumed part.
const IRQ_CAP: u64 = 2_000_000;
/// Tick word counts per read in a resumed handler. ASSUMED, as `nord-lle`'s sample bind: the real
/// timer counts inside a handler; the rate is a model.
const RESUMED_TICK_STEP: u64 = 1;
/// Set to `1` to turn [`Machine::irq_defer`] on in [`Machine::prepare_system`].
pub const DEFER_ENV: &str = "NS4_ARM_IRQ_DEFER";

/// The value of [`DEFER_ENV`] as a switch.
pub(super) fn defer_from(value: Option<std::ffi::OsString>) -> bool {
    value.is_some_and(|v| v == "1")
}

impl Machine {
    /// Run the registered handler of system interrupt `irq` as a call (`arm_steady.inject_irq`).
    ///
    /// The tick word is frozen inside it unless `irq_tick_step` asks otherwise. A handler that
    /// waits on the word can then never return (a piano note-off, a sample note-on, D425), so one
    /// that uses up its cap is resumed where it stopped with the word counting
    /// ([`RESUMED_TICK_STEP`]) and counted in `irq_time_resumed`. Handlers that return within the
    /// cap run as before. One that still does not return is counted in `irq_unfinished`.
    ///
    /// With [`Machine::irq_defer`] set (opt-in, `ns4-irqd`), an injection while the CPSR I bit is
    /// set does not run the handler: the interrupt stays pending and [`Machine::run`] delivers it
    /// before the first instruction that runs unmasked.
    pub fn inject_irq(&mut self, irq: u32) -> u32 {
        if self.cpu.irq_off {
            self.irq_while_masked += 1;
        }
        self.keybed_tick(irq);
        let handler = self.handler_of(irq);
        if handler == 0 {
            return handler;
        }
        if self.irq_defer && self.cpu.irq_off {
            // one pending bit per source, as an interrupt controller: a second one merges
            self.irq_deferred += u64::from(self.irq_pending >> irq & 1 == 0);
            self.irq_pending |= 1 << irq;
            return handler;
        }
        self.irq_pending &= !(1 << irq);
        self.run_handler(handler);
        handler
    }

    fn handler_of(&mut self, irq: u32) -> u32 {
        self.bus.read32(self.layout.irq_table + 4 * irq)
    }

    /// True when [`Machine::run`] has a pending interrupt to deliver before the next instruction.
    #[inline]
    pub(crate) fn irq_deliverable(&self) -> bool {
        self.irq_pending != 0 && !self.irq_serving && !self.cpu.irq_off
    }

    /// Deliver the pending interrupt with the lowest system interrupt number (ASSUMED order: the
    /// AINTC priority map is not read). The handler's instructions are not charged to the caller's
    /// budget, as those of a direct injection between ticks are not.
    pub(crate) fn deliver_pending_irq(&mut self) {
        let irq = self.irq_pending.trailing_zeros();
        self.irq_pending &= !(1 << irq);
        let handler = self.handler_of(irq);
        if handler != 0 {
            let insns = self.cpu.insns;
            self.run_handler(handler);
            self.cpu.insns = insns;
        }
    }

    /// Run `handler` as a call and restore the CPU. No other pending interrupt is delivered
    /// inside it (the hardware masks them in IRQ mode).
    fn run_handler(&mut self, handler: u32) {
        let frozen = self.bus.tick_step == 0;
        if frozen && self.irq_tick_step != 0 {
            self.start_irq_time(self.irq_tick_step);
        }
        let interrupted = self.cpu.clone();
        let outer = std::mem::replace(&mut self.irq_serving, true);
        self.enter_call(handler, &[]);
        let (_, mut stop) = self.run(IRQ_CAP, SENTINEL, None);
        if stop == Stop::Budget && frozen && self.irq_tick_step == 0 {
            self.irq_time_resumed += 1;
            self.start_irq_time(RESUMED_TICK_STEP);
            stop = self.run(IRQ_CAP, SENTINEL, None).1;
        }
        self.irq_serving = outer;
        self.leave_call(interrupted);
        if stop != Stop::Until {
            self.irq_unfinished += 1;
        }
        if frozen && self.bus.tick_step != 0 {
            // the counter keeps what the handler saw: the main line reads it afterwards
            self.bus.tick_step = 0;
            self.bus.irq_t0 = None;
        }
    }

    /// Lets the frozen tick word count `step` per read, from the value the firmware holds.
    fn start_irq_time(&mut self, step: u64) {
        let a = super::sysbus::TICK_ADDRESS;
        self.bus.tick_t =
            u64::from(self.bus.mem.read32(a)) | u64::from(self.bus.mem.read32(a + 4)) << 32;
        self.bus.tick_step = step;
        self.bus.irq_t0 = Some(self.bus.tick_t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::boot::TIMER_IRQ;
    use crate::machine::layout::Layout;

    const CODE: u32 = 0xC000_0000;
    const HANDLER: u32 = 0xC000_0100;
    /// Counter the test handler increments.
    const HITS: u32 = 0xC000_0200;

    fn tiny() -> Machine {
        let mut m = Machine::new();
        m.load_firmware(&0xE12F_FF1Eu32.to_le_bytes(), &[1, 2, 3, 4]);
        m
    }

    /// A masked main line that stores `r2` (the handler's hit count) into `r5` while still
    /// inside the critical section, unmasks, then spins:
    /// `ldr r0,=HITS ; nop ; ldr r5,[r0] ; msr cpsr_c,#0x13 ; ldr r6,[r0] ; b .`
    fn critical_section(predecode: bool) -> Machine {
        let mut m = Machine::new();
        m.predecode = predecode;
        let main = [
            0xE59F_0014u32, // ldr r0, =HITS
            0xE1A0_0000,    // nop
            0xE590_5000,    // ldr r5, [r0]
            0xE321_F013,    // msr cpsr_c, #0x13
            0xE590_6000,    // ldr r6, [r0]
            0xEAFF_FFFE,    // b .
            0xE1A0_0000,    // nop
            HITS,
        ];
        // ldr r1,=HITS ; ldr r2,[r1] ; add r2,r2,#1 ; str r2,[r1] ; bx lr
        let handler = [
            0xE59F_100Cu32,
            0xE591_2000,
            0xE282_2001,
            0xE581_2000,
            0xE12F_FF1E,
            HITS,
        ];
        for (i, w) in main.iter().enumerate() {
            m.bus.mem.write32(CODE + 4 * i as u32, *w);
        }
        for (i, w) in handler.iter().enumerate() {
            m.bus.mem.write32(HANDLER + 4 * i as u32, *w);
        }
        m.bus
            .mem
            .write32(m.layout.irq_table + 4 * TIMER_IRQ, HANDLER);
        m.cpu.r[13] = 0x7000_8000;
        m.cpu.r[15] = CODE;
        assert!(m.cpu.irq_off, "reset state is masked");
        m
    }

    #[test]
    fn a_masked_interrupt_waits_for_the_unmask_when_asked() {
        for predecode in [false, true] {
            let mut m = critical_section(predecode);
            m.irq_defer = true;
            m.run(2, 0, None);
            m.inject_irq(TIMER_IRQ);
            assert_eq!((m.read32(HITS), m.irq_pending), (0, 1 << TIMER_IRQ));
            m.inject_irq(TIMER_IRQ);
            assert_eq!((m.irq_deferred, m.irq_while_masked), (1, 2), "merged");
            assert_eq!(
                m.run(10, 0, None),
                (10, Stop::Budget),
                "handler not charged"
            );
            assert_eq!((m.reg(5), m.reg(6)), (0, 1), "after the msr, not before");
            assert_eq!((m.read32(HITS), m.irq_pending), (1, 0));
            assert_eq!((m.irq_unfinished, m.cpu.irq_off), (0, false));
        }
    }

    #[test]
    fn by_default_a_masked_interrupt_runs_at_once() {
        let mut m = critical_section(true);
        m.run(2, 0, None);
        m.inject_irq(TIMER_IRQ);
        assert_eq!((m.read32(HITS), m.irq_pending, m.irq_deferred), (1, 0, 0));
        m.run(10, 0, None);
        assert_eq!((m.reg(5), m.reg(6)), (1, 1));
    }

    #[test]
    fn the_unmask_on_the_last_instruction_of_a_budget_delivers_at_once() {
        let mut m = critical_section(true);
        m.irq_defer = true;
        m.inject_irq(TIMER_IRQ);
        m.run(3, 0, None);
        assert_eq!(m.irq_pending, 1 << TIMER_IRQ, "still masked");
        assert_eq!(m.run(1, 0, None), (1, Stop::Budget)); // the `msr`
        assert_eq!((m.irq_pending, m.read32(HITS)), (0, 1));
    }

    #[test]
    fn a_pending_interrupt_stays_pending_while_masked_and_ends_a_wfi() {
        // mcr p15,0,r0,c7,c0,4 (WFI) ; b .   with IRQs masked throughout
        let mut m = critical_section(true);
        m.bus.mem.write32(CODE, 0xEE07_0F90);
        m.bus.mem.write32(CODE + 4, 0xEAFF_FFFE);
        m.irq_defer = true;
        m.inject_irq(TIMER_IRQ);
        assert_eq!(m.run(20, 0, None), (20, Stop::Budget), "WFI woke");
        assert_eq!((m.read32(HITS), m.irq_pending), (0, 1 << TIMER_IRQ));
    }

    #[test]
    fn the_idle_probe_does_not_skip_past_a_pending_interrupt() {
        let mut m = critical_section(true);
        m.irq_defer = true;
        m.inject_irq(TIMER_IRQ);
        assert_eq!(m.probe_idle(100), (None, None));
        assert_eq!(m.cpu.insns, 0);
    }

    #[test]
    fn the_superblock_driver_delivers_like_the_interpreter() {
        use crate::machine::sb::{run::run_sb_full, SbConfig, SbState};
        let mut m = critical_section(true);
        m.irq_defer = true;
        m.inject_irq(TIMER_IRQ);
        let mut sb = SbState {
            cfg: SbConfig::on(),
            ..SbState::default()
        };
        run_sb_full(&mut m, &mut sb, 10, 0, None);
        assert_eq!((m.reg(5), m.reg(6), m.irq_pending), (0, 1, 0));
    }

    #[test]
    fn the_defer_switch_reads_one_and_nothing_else() {
        assert!(defer_from(Some("1".into())));
        assert!(!defer_from(Some("0".into())));
        assert!(!defer_from(None));
        assert!(!Machine::new().irq_defer, "opt-in");
    }

    #[test]
    fn a_timer_handler_that_does_not_return_in_its_budget_is_counted() {
        let run = |first_word: u32| {
            let mut m = Machine::new();
            m.bus.mem.write32(0xC000_0000, first_word);
            m.bus
                .mem
                .write32(m.layout.irq_table + 4 * TIMER_IRQ, 0xC000_0000);
            m.inject_irq(TIMER_IRQ);
            m.irq_unfinished
        };
        assert_eq!(run(0xE12F_FF1E), 0, "`bx lr` returns at once");
        assert_eq!(
            run(0xEAFF_FFFE),
            1,
            "`b .` is abandoned at the 2,000,000 cap"
        );
    }

    /// `t0 = *tick; while *tick - t0 < 1000 {}; bx lr` as the timer handler: a wait that the
    /// frozen word never ends (the piano note-off handler has one).
    fn waiting_on_the_tick_word() -> Machine {
        let mut m = Machine::new();
        let words = [
            0xE59F_1018u32, // ldr r1, =TICK_ADDRESS
            0xE591_0000,    // ldr r0, [r1]
            0xE591_2000,    // loop: ldr r2, [r1]
            0xE042_2000,    // sub r2, r2, r0
            0xE352_0FFA,    // cmp r2, #1000
            0x3AFF_FFFB,    // blo loop
            0xE12F_FF1E,    // bx lr
            0xE1A0_0000,    // nop
            0x8000_1DC0,    // TICK_ADDRESS
        ];
        for (i, w) in words.iter().enumerate() {
            m.bus.mem.write32(0xC000_0000 + 4 * i as u32, *w);
        }
        m.bus
            .mem
            .write32(m.layout.irq_table + 4 * TIMER_IRQ, 0xC000_0000);
        m.enable_real_timer();
        m
    }

    #[test]
    fn a_handler_waiting_on_the_frozen_tick_word_is_resumed_with_time_running() {
        let mut m = waiting_on_the_tick_word();
        m.cpu.r[5] = 77;
        m.inject_irq(TIMER_IRQ);
        assert_eq!((m.irq_unfinished, m.irq_time_resumed), (0, 1));
        assert_eq!((m.cpu.r[5], m.bus.tick_step), (77, 0), "state restored");
        assert_eq!(m.bus.irq_t0, None);
    }

    #[test]
    fn a_step_chosen_by_the_caller_needs_no_resume() {
        let mut m = waiting_on_the_tick_word();
        m.irq_tick_step = 1;
        m.inject_irq(TIMER_IRQ);
        assert_eq!((m.irq_unfinished, m.irq_time_resumed), (0, 0));
    }

    #[test]
    fn the_tick_word_counts_inside_an_interrupt_only_when_asked() {
        let run = |step: u64| {
            let mut m = Machine::new();
            let words = [
                0xE59F_1008u32,
                0xE591_0000,
                0xE591_2000,
                0xE12F_FF1E,
                0x8000_1DC0,
            ];
            for (i, w) in words.iter().enumerate() {
                m.bus.mem.write32(0xC000_0000 + 4 * i as u32, *w);
            }
            m.bus
                .mem
                .write32(m.layout.irq_table + 4 * TIMER_IRQ, 0xC000_0000);
            m.bus.mem.write32(0x8000_1DC0, 100);
            m.bus.tick_step = 0;
            m.irq_tick_step = step;
            m.inject_irq(TIMER_IRQ);
            (m.bus.tick_t, m.bus.tick_step)
        };
        assert_eq!(run(0).1, 0);
        assert_eq!(run(0).0, 0, "frozen: the word is never advanced");
        assert_eq!(
            run(5),
            (110, 0),
            "two reads of 5 from the held 100, then frozen again"
        );
    }

    #[test]
    fn inject_irq_calls_the_registered_handler_and_restores_state() {
        let mut m = tiny();
        // handler at 0xC0000100: add r4,r4,#1 ; bx lr   (r4 is callee-saved here: prove restore)
        m.bus.mem.write32(0xC000_0100, 0xE284_4001);
        m.bus.mem.write32(0xC000_0104, 0xE12F_FF1E);
        m.write32(Layout::V166.irq_table + 4 * TIMER_IRQ, 0xC000_0100);
        m.cpu.r = [0; 16];
        m.cpu.r[4] = 10;
        m.cpu.r[13] = 0x7000_8000;
        m.cpu.r[15] = 0xC000_0000;
        assert_eq!(m.inject_irq(TIMER_IRQ), 0xC000_0100);
        assert_eq!(
            (m.reg(4), m.reg(13), m.reg(15)),
            (10, 0x7000_8000, 0xC000_0000)
        );
        assert_eq!(m.cpu.insns, 2);
    }
}
