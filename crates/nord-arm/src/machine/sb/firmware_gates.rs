//! Gate G1 layers L2 and L3 on a real OS image (`docs/specs/arm0-superblocks.md`). Reads
//! `NS4_ARM_CODE_166`/`_168` and `NS4_ARM_SRAM_*` and returns early when they are unset; no
//! firmware is in the repository and nothing of it is printed (D20, D128). The EEPROM is blank
//! (`0xFF`), as for the G0 counters.
//!
//! ```text
//! NS4_SB_GATE=1 cargo test --release -p nord-arm --lib sb::firmware_gates -- --nocapture
//! ```
//!
//! Without `NS4_SB_GATE=1` the run is short (a tenth of each phase, two budgets).

use super::config::SbConfig;
use super::idle::run_idle_skip_v2;
use super::run::run_sb_full;
use super::shadow::lockstep;
use super::testkit::{env_u64, snapshot};
use super::SbState;
use crate::cpu::Fault;
use crate::machine::boot::TIMER_IRQ;
use crate::machine::idle::IdleStats;
use crate::machine::metrics::digest_messages;
use crate::machine::uart::{note_off, note_on};
use crate::machine::{Machine, Stop, LOW_MEMORY, SENTINEL, STACK_TOP};

/// The six phases of `arm-sb-bench`: ticks and the keys pressed (`true`) or released.
const PHASES: [(&str, u64, usize, bool); 6] = [
    ("load", 800, 0, false),
    ("idle", 300, 0, false),
    ("key1 on", 200, 1, true),
    ("key1 off", 200, 1, false),
    ("key8 on", 200, 8, true),
    ("key8 off", 200, 8, false),
];
const KEYS: [u8; 8] = [60, 62, 64, 65, 67, 69, 71, 72];

/// Instructions between the interrupt checks of `Machine::boot_system`.
const BOOT_CHUNK: u64 = 200_000;

/// An OS image set up and at the boot entry, per available OS version.
#[track_caller]
fn prepared() -> Vec<(&'static str, Machine)> {
    ["168", "166"]
        .into_iter()
        .filter_map(|v| {
            let read = |k: &str| {
                let name = format!("{k}_{v}");
                std::env::var_os(&name)
                    .map(|p| std::fs::read(&p).unwrap_or_else(|e| panic!("{name}={p:?}: {e}")))
            };
            let (Some(code), Some(sram)) = (read("NS4_ARM_CODE"), read("NS4_ARM_SRAM")) else {
                nord_testskip::skip(format_args!("NS4_ARM_CODE_{v} / NS4_ARM_SRAM_{v} unset"));
                return None;
            };
            let mut m = Machine::new();
            m.prepare_system(&code, &sram).expect("init array");
            if let Some(i2c) = m.bus.i2c.as_mut() {
                i2c.load_image(&vec![0xFF; 0x4_0000]);
            }
            Some((v, m))
        })
        .collect()
}

/// The booted machine, ready for ticks, per available OS version.
#[track_caller]
fn booted() -> Vec<(&'static str, Machine)> {
    prepared()
        .into_iter()
        .map(|(v, mut m)| {
            let (_, _, stop) = m.boot_system(1_500_000_000, &mut IdleStats::default());
            assert_eq!(stop, Stop::StopPc, "boot of v{v}");
            m.install_dsp_ports();
            m.install_dsp_return();
            m.enable_real_timer();
            (v, m)
        })
        .collect()
}

fn keys(m: &mut Machine, n: usize, on: bool) {
    for &k in &KEYS[..n] {
        m.send_midi(&if on {
            note_on(k, 100, 0)
        } else {
            note_off(k, 0)
        });
    }
}

/// The tail of a tick (`Machine::run_tick_idle`).
fn tail(m: &mut Machine) {
    m.bus.mem.zero(0, LOW_MEMORY as usize);
    m.inject_irq(TIMER_IRQ);
}

/// How a candidate runs the body of a tick.
enum Body {
    Tiers(Box<SbState>),
    /// Exact idle skipping v2 on the interpreter.
    Idle2,
}

fn tiers(cfg: SbConfig) -> Body {
    Body::Tiers(Box::new(SbState {
        cfg,
        ..SbState::default()
    }))
}

fn candidates() -> Vec<(&'static str, Body)> {
    let on = SbConfig::on();
    let warm = SbConfig {
        hot: SbConfig::default().hot,
        ..on.clone()
    };
    let cap3 = SbConfig {
        max_uops: 3,
        ..on.clone()
    };
    vec![
        ("t2 hot=default", tiers(warm)),
        ("t2 hot=0", tiers(on)),
        ("t2 cap=3", tiers(cap3)),
        ("t2 off", tiers(SbConfig::default())),
        ("idle v2", Body::Idle2),
    ]
}

/// L2: state and message digest of every tick equal the interpreter's (`predecode = false`).
#[test]
fn every_tick_matches_the_interpreter_on_the_real_firmware() {
    let full = std::env::var_os("NS4_SB_GATE").is_some();
    let budgets: &[u64] = if full {
        &[100_000, 150_000, 200_000, 300_000, 456_000]
    } else {
        &[150_000, 456_000]
    };
    let scale = if full { 1 } else { 10 };
    for (v, boot) in booted() {
        for &budget in budgets {
            let mut reference = boot.clone();
            reference.predecode = false;
            let mut others: Vec<_> = candidates()
                .into_iter()
                .map(|(name, body)| (name, body, boot.clone()))
                .collect();
            let mut ticks = 0;
            for (phase, n, count, on) in PHASES {
                for t in 0..n / scale {
                    if t == 0 {
                        keys(&mut reference, count, on);
                        others.iter_mut().for_each(|(_, _, m)| keys(m, count, on));
                    }
                    let want_stop = reference.run(budget, 0, None).1;
                    assert_eq!(want_stop, Stop::Budget, "v{v} {phase} tick {t}");
                    tail(&mut reference);
                    let want = (
                        reference.state_hash(),
                        reference.cpu.insns,
                        digest_messages(&reference.drain_messages()),
                    );
                    for (name, body, m) in &mut others {
                        let stop = match body {
                            Body::Tiers(sb) => run_sb_full(m, sb, budget, 0, None).1,
                            Body::Idle2 => run_idle_skip_v2(m, budget, &mut IdleStats::default()),
                        };
                        assert_eq!(stop, Stop::Budget, "v{v} {name} {phase} tick {t}");
                        tail(m);
                        let got = (
                            m.state_hash(),
                            m.cpu.insns,
                            digest_messages(&m.drain_messages()),
                        );
                        assert_eq!(
                            got,
                            want,
                            "v{v} budget {budget} {name}: {phase} tick {t} differs: {:?}",
                            snapshot(m, None).diff(&snapshot(&reference, None))
                        );
                    }
                    ticks += 1;
                }
            }
            for (name, body, _) in &others {
                if let Body::Tiers(sb) = body {
                    println!(
                        "v{v} budget {budget} {name}: {ticks} ticks equal, {:?}",
                        sb.stats
                    );
                }
            }
        }
    }
}

/// L3: chunked lockstep over the start of each phase (the whole phase with `NS4_SB_GATE=1`).
/// `NS4_SB_L3_BUDGET` sets the instructions per tick (default 200,000).
#[test]
fn lockstep_is_clean_over_the_real_firmware() {
    let full = std::env::var_os("NS4_SB_GATE").is_some();
    for (v, mut m) in booted() {
        let mut sb = SbState {
            cfg: SbConfig::on(),
            ..SbState::default()
        };
        let budget = env_u64("NS4_SB_L3_BUDGET", 200_000);
        let mut compared = 0;
        for (phase, n, count, on) in PHASES {
            keys(&mut m, count, on);
            for t in 0..if full { n } else { 2 } {
                let (n, stop) = lockstep(&mut m, &mut sb, 100_000, budget, 0, None)
                    .unwrap_or_else(|d| panic!("v{v} {phase} tick {t}: {d:?}"));
                assert_eq!(stop, Stop::Budget, "v{v} {phase} tick {t}");
                compared += n;
                tail(&mut m);
                m.drain_messages();
            }
        }
        println!("v{v}: budget {budget}, {compared} instructions in lockstep");
    }
}

/// L3 over the boot: the loop of `Machine::boot_system` without idle skipping, which only skips
/// instructions that change nothing. Runs with `NS4_SB_GATE=1` to the main loop, else 4 M.
#[test]
fn lockstep_is_clean_over_the_real_boot() {
    let full = std::env::var_os("NS4_SB_GATE").is_some();
    let max = if full { 1_500_000_000 } else { 4_000_000 };
    for (v, mut m) in prepared() {
        m.cpu.r[13] = STACK_TOP - 0x1000;
        m.cpu.r[14] = SENTINEL;
        m.cpu.thumb = false;
        m.cpu.r[15] = m.layout.app_thunk;
        let main_loop = m.layout.main_loop;
        let mut sb = SbState {
            cfg: SbConfig::on(),
            ..SbState::default()
        };
        let start = m.cpu.insns;
        let mut skipped = 0;
        while m.cpu.insns - start < max && m.cpu.r[15] != main_loop {
            let end = m.cpu.insns + BOOT_CHUNK;
            let (_, stop) = lockstep(
                &mut m,
                &mut sb,
                100_000,
                BOOT_CHUNK,
                SENTINEL,
                Some(main_loop),
            )
            .unwrap_or_else(|d| panic!("v{v} boot: {d:?}"));
            match stop {
                Stop::Budget => {}
                Stop::StopPc => break,
                // `run_idle_skip`: a wait for interrupt skips the rest of the chunk
                Stop::Fault(Fault::Wfi) => {
                    skipped += end - m.cpu.insns;
                    m.cpu.insns = end;
                }
                other => panic!("v{v} boot: {other:?} at {:#x}", m.cpu.r[15]),
            }
            m.bus.mem.zero(0, LOW_MEMORY as usize);
            if (m.layout.wait_loop.0..=m.layout.wait_loop.1).contains(&m.cpu.r[15]) {
                m.inject_irq(TIMER_IRQ);
            }
        }
        assert!(
            !full || m.cpu.r[15] == main_loop,
            "v{v}: main loop not reached"
        );
        println!(
            "v{v}: boot, {} instructions in lockstep",
            m.cpu.insns - start - skipped
        );
    }
}
