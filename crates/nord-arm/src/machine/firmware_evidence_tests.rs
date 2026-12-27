//! Checks of harness values against the real firmware (audit rows A03 and A18, OQ84). Each test
//! runs for every OS version whose `NS4_ARM_CODE_166` / `_168` and `NS4_ARM_SRAM_166` / `_168`
//! (paths of `bank0_CODE.bin` and `bank0_SRAM.bin`) are set, and returns early when they are
//! unset (a set path that cannot be read fails): no firmware is in the repository. Run with:
//! `cargo test --release -p nord-arm --lib firmware_evidence`.

use super::boot::{PAD, TIMER_IRQ};
use super::idle::IdleStats;
use super::sysbus::{FAKE_BASE, TICK_ADDRESS};
use super::system::Message;
use super::{Hook, Machine, Stop, LOW_MEMORY, SENTINEL, STACK_TOP};

/// The timer interrupt handler both OS versions register for system interrupt 22.
const TICK_HANDLER: u32 = 0x8000_07D8;

/// The bytes of the image at `path`; `None` when the variable is unset. A variable that is set to
/// a path that cannot be read fails, so a stale path never looks like a passed check.
fn image(name: &str, path: Option<std::ffi::OsString>) -> Option<Vec<u8>> {
    let path = path?;
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("{name}={path:?}: {e}")))
}

/// One prepared machine per available OS version.
#[track_caller]
fn machines() -> Vec<(&'static str, Machine)> {
    ["166", "168"]
        .into_iter()
        .filter_map(|v| {
            let read = |k: &str| {
                let name = format!("{k}_{v}");
                image(&name, std::env::var_os(&name))
            };
            let (code, sram) = (read("NS4_ARM_CODE"), read("NS4_ARM_SRAM"));
            let (Some(code), Some(sram)) = (code, sram) else {
                nord_testskip::skip(format_args!("NS4_ARM_CODE_{v} / NS4_ARM_SRAM_{v} unset"));
                return None;
            };
            let mut m = Machine::new();
            m.prepare_system(&code, &sram).expect("init array");
            Some((v, m))
        })
        .collect()
}

#[test]
fn an_unset_image_variable_skips() {
    assert_eq!(image("NS4_ARM_CODE_166", None), None);
}

#[test]
#[should_panic(expected = "NS4_ARM_CODE_166=")]
fn a_set_image_variable_that_cannot_be_read_fails() {
    image("NS4_ARM_CODE_166", Some("no/such/image.bin".into()));
}

fn boot(m: &mut Machine) {
    let (_, _, stop) = m.boot_system(1_500_000_000, &mut IdleStats::default());
    assert_eq!(stop, Stop::StopPc);
}

fn tick_word(m: &mut Machine) -> u64 {
    u64::from(m.read32(TICK_ADDRESS)) | u64::from(m.read32(TICK_ADDRESS + 4)) << 32
}

#[test]
fn the_timer_handler_adds_one_to_the_tick_word() {
    for (v, mut m) in machines() {
        boot(&mut m);
        m.enable_real_timer();
        let before = tick_word(&mut m);
        for n in 1..=3 {
            assert_eq!(m.inject_irq(TIMER_IRQ), TICK_HANDLER, "v{v}");
            assert_eq!(tick_word(&mut m), before + n, "v{v}");
        }
    }
}

#[test]
fn the_firmware_port_object_holds_the_pad_flags() {
    for (v, mut m) in machines() {
        boot(&mut m);
        let object = m.read32(m.layout.port_object_ptr);
        // the constructor replaced the harness object, so these bytes are the firmware's own
        assert_ne!(object, FAKE_BASE, "v{v}");
        let flags: [u8; 5] = std::array::from_fn(|c| m.bus.mem.read8(object + 0x90 + c as u32));
        assert_eq!(flags, PAD, "v{v}");
    }
}

#[test]
fn r5_is_already_zero_where_the_count_check_stub_clears_it() {
    for (v, mut m) in machines() {
        let at = m.layout.spi_count_check;
        m.add_hook(at, Hook::CaptureRegs([5; 4]));
        boot(&mut m);
        let rows = &m.call_captures[&at];
        assert_eq!(rows.len(), 24, "v{v}");
        assert!(rows.iter().all(|r| r[0] == 0), "v{v}");
    }
}

/// Boot with the harness tick (`step` per read) and keep the messages.
fn boot_stepped(m: &mut Machine, step: u64) -> Vec<Message> {
    m.bus.tick_step = step;
    m.bus.capture_real_ports();
    boot(m);
    std::mem::take(&mut m.bus.messages)
}

/// Boot with a frozen tick word that only the timer interrupt moves, one per `insns`; returns the
/// messages the bus kept (those of the real ports only after `capture_real_ports`).
fn boot_timer_driven(m: &mut Machine, insns: u64) -> Vec<Message> {
    m.bus.tick_step = 0;
    m.cpu.r[13] = STACK_TOP - 0x1000;
    m.cpu.r[14] = SENTINEL;
    m.cpu.thumb = false;
    m.cpu.r[15] = m.layout.app_thunk;
    let main_loop = m.layout.main_loop;
    let mut messages = Vec::new();
    for _ in 0..2_000_000 {
        let (_, stop) = m.run_chunked(Some(main_loop), insns, insns);
        messages.append(&mut m.bus.messages);
        m.bus.mem.zero(0, LOW_MEMORY as usize);
        if stop != Stop::Budget {
            assert_eq!(stop, Stop::StopPc);
            return messages;
        }
        if !m.cpu.irq_off {
            m.inject_irq(TIMER_IRQ);
        }
    }
    panic!("the timer driven boot did not reach the main loop");
}

#[test]
fn a_timer_driven_boot_sends_what_a_1000_step_boot_sends_and_56_fewer_than_5000() {
    let new = || machines().into_iter();
    for (((v, mut a), (_, mut b)), (_, mut c)) in new().zip(new()).zip(new()) {
        let harness = boot_stepped(&mut a, 5_000);
        let short = boot_stepped(&mut b, 1_000);
        // 19,000 instructions per tick: the engine's hardware ceiling (D268)
        c.bus.capture_real_ports();
        let timer = boot_timer_driven(&mut c, 19_000);
        assert_eq!(timer, short, "v{v}");
        let mut extra = harness.clone();
        for m in &timer {
            let at = extra.iter().position(|x| x == m).expect("in the 5000 boot");
            extra.remove(at);
        }
        let per_chip = |comm| {
            extra
                .iter()
                .filter(|m| m.path == 2 && m.comm == comm)
                .count()
        };
        assert_eq!(
            (extra.len(), per_chip(0), per_chip(1)),
            (56, 40, 16),
            "v{v}"
        );
    }
}

/// What the engine sees: the messages of 2,000 timer ticks after the boot, set up as
/// `nord_lle`'s `Arm0::from_booted` does (the boot's own messages are not kept).
fn after_boot(m: &mut Machine) -> Vec<(u8, u8, u32, u32)> {
    m.bus.messages.clear();
    m.install_dsp_ports();
    m.install_dsp_return();
    m.enable_real_timer();
    let mut idle = IdleStats::default();
    let mut sent = Vec::new();
    for tick in 0..2_000 {
        assert_eq!(
            m.run_tick_idle(200_000, &mut idle),
            Stop::Budget,
            "tick {tick}"
        );
        // drained as the engine drains, so the DSP return model sees every message
        sent.extend(
            m.drain_messages()
                .into_iter()
                .map(|x| (x.path, x.comm, x.word1, x.word2)),
        );
    }
    sent
}

/// Needs `NS4_ARM_EEPROM` too: a formatted EEPROM image
/// (`arm-tick-census run CODE SRAM --eeprom formatted --save-eeprom FILE`).
#[test]
fn after_the_boot_a_5000_step_sends_the_timer_driven_set_and_1000_sends_28_more() {
    let Some(eeprom) = image("NS4_ARM_EEPROM", std::env::var_os("NS4_ARM_EEPROM")) else {
        nord_testskip::skip("NS4_ARM_EEPROM unset");
        return;
    };
    let new = || {
        machines().into_iter().map(|(v, mut m)| {
            m.bus.i2c.as_mut().expect("board").load_image(&eeprom);
            (v, m)
        })
    };
    for (((v, mut a), (_, mut b)), (_, mut c)) in new().zip(new()).zip(new()) {
        let run = |m: &mut Machine, step| {
            m.bus.tick_step = step;
            boot(m);
            after_boot(m)
        };
        let mut harness = run(&mut a, 5_000);
        let short = run(&mut b, 1_000);
        boot_timer_driven(&mut c, 19_000);
        let mut timer = after_boot(&mut c);
        assert_eq!((timer.len(), short.len()), (15_311, 15_339), "v{v}");
        assert_ne!(harness, timer, "v{v}: the order differs");
        harness.sort_unstable();
        timer.sort_unstable();
        assert_eq!(harness, timer, "v{v}");
    }
}

#[test]
fn the_word_read_routine_is_the_one_the_arm_calls() {
    for (v, mut m) in machines() {
        let at = m.dsp_word_read_address().expect("a known OS");
        m.add_hook(at, Hook::CaptureCall);
        boot(&mut m);
        m.install_dsp_ports();
        m.enable_real_timer();
        for _ in 0..2_000 {
            m.run_tick(200_000);
        }
        let lr = m.call_captures.get(&at).expect("called")[0][3];
        // the caller's `bl`, just before the return address, targets exactly this address
        let word = m.read32(lr - 4);
        assert_eq!(word >> 24, 0xEB, "v{v}: not called by `bl`");
        let target = (lr + 4).wrapping_add(((word << 8) as i32 >> 6) as u32);
        assert_eq!(target, at, "v{v}");
    }
}

/// `REAL_PORTS`: the firmware's own device objects store to these registers, so a capture of
/// them during the boot holds the messages of every one of the five DSP chips.
#[test]
fn the_boot_stores_to_every_real_dsp_port() {
    for (v, mut m) in machines() {
        let messages = boot_stepped(&mut m, 1_000);
        let count = |path: u8, comm: u32| {
            messages
                .iter()
                .filter(|x| x.path == path && u32::from(x.comm) == comm)
                .count()
        };
        let counts: Vec<usize> = super::sysbus::REAL_PORTS
            .iter()
            .map(|&(_, path, comm)| count(path, comm))
            .collect();
        eprintln!("v{v}: messages per real port {counts:?}");
        // boot messages of FX, PNO, ORG, SY and SMP, in comm order: a swapped pair changes the list
        assert_eq!(counts, [2475, 40956, 37014, 290, 24], "v{v}");
    }
}
