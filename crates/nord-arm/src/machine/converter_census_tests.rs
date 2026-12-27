//! What the ARM sends to the peripherals that could set up an audio converter, and how it sets up
//! its own audio port (OQ45 b, `docs/research/audio-clock.md` section 8). Reads real OS images
//! (`NS4_ARM_CODE_166`/`_168` and `NS4_ARM_SRAM_*`, see `firmware_evidence_tests.rs`) and returns
//! early when they are unset.

use super::idle::IdleStats;
use super::{Machine, Stop};
use std::collections::BTreeSet;

const SPI0: (u32, u32) = (0x01C4_1000, 0x01C4_2000);
const MCASP1: u32 = 0x01D0_4000;
/// `SPIDAT0` and `SPIDAT1`, the two transmit registers.
const SPIDAT: [u32; 2] = [0x38, 0x3C];
/// McASP register offsets (TI McASP register map, ASSUMED: not re-read from the AM17x TRM in this
/// pass; the decoded values are self-consistent, see the note).
const PDIR: u32 = 0x14;
const RFMT: u32 = 0x68;
const AFSRCTL: u32 = 0x6C;
const ACLKRCTL: u32 = 0x70;
const AHCLKRCTL: u32 = 0x74;
const RTDM: u32 = 0x78;
const XFMT: u32 = 0xA8;
const AFSXCTL: u32 = 0xAC;
const ACLKXCTL: u32 = 0xB0;
const AHCLKXCTL: u32 = 0xB4;
const XTDM: u32 = 0xB8;
const SRCTL0: u32 = 0x180;

/// Bits 15:7 of `AFSRCTL` / `AFSXCTL`: TDM slots per frame.
fn tdm_slots(afsctl: u32) -> u32 {
    (afsctl >> 7) & 0x1FF
}

/// Bits 7:4 of `RFMT` / `XFMT`: slot size, `n` means `2 * (n + 1)` bits.
fn slot_bits(fmt: u32) -> u32 {
    2 * (((fmt >> 4) & 0xF) + 1)
}

#[test]
fn the_tdm_fields_decode() {
    assert_eq!((tdm_slots(0xA00), slot_bits(0x0001_80F0)), (20, 32));
}

#[test]
fn the_boot_sets_no_converter_and_makes_mcasp1_a_tdm_slave() {
    for v in ["168", "166"] {
        let read = |k: &str| {
            let name = format!("{k}_{v}");
            std::env::var_os(&name)
                .map(|p| std::fs::read(&p).unwrap_or_else(|e| panic!("{name}={p:?}: {e}")))
        };
        let (Some(code), Some(sram)) = (read("NS4_ARM_CODE"), read("NS4_ARM_SRAM")) else {
            nord_testskip::skip(format_args!("NS4_ARM_CODE_{v} / NS4_ARM_SRAM_{v} unset"));
            continue;
        };
        let mut m = Machine::new();
        m.prepare_system(&code, &sram).expect("init array");
        m.bus.watch_registers(&[SPI0, (MCASP1, MCASP1 + 0x1000)]);
        let (_, _, stop) = m.boot_system(1_500_000_000, &mut IdleStats::default());
        assert_eq!(stop, Stop::StopPc, "boot of v{v}");

        let i2c = m.bus.i2c.iter().flat_map(|b| &b.log);
        let slaves: BTreeSet<u32> = i2c.map(|&(slave, _, _)| slave).collect();
        assert_eq!(slaves, BTreeSet::from([0x50, 0x51]), "v{v}: EEPROMs only");

        let trace = m.bus.trace.clone();
        let trace = trace.as_ref().expect("watched");
        assert_eq!(trace.dropped, 0);
        for off in SPIDAT {
            // one set-up write of the format bits, the 16 data bits are always zero
            for (_, value, _) in trace.values_at(SPI0.0 + off) {
                assert_eq!(value & 0xFFFF, 0, "v{v}: SPI0 sends {value:#x}");
            }
        }
        // a register keeps the last value stored (the harness maps the block as memory)
        let mut only = |off: u32| {
            assert!(
                !trace.values_at(MCASP1 + off).is_empty(),
                "v{v}: +{off:#x} unwritten"
            );
            m.bus.mem.read32(MCASP1 + off)
        };
        for off in [AFSRCTL, AFSXCTL] {
            assert_eq!(only(off), 0xA00, "v{v}: 20 slots, external frame sync");
            assert_eq!(tdm_slots(only(off)), 20);
        }
        for off in [RFMT, XFMT] {
            assert_eq!(slot_bits(only(off)), 32, "v{v}");
        }
        for off in [ACLKRCTL, AHCLKRCTL, ACLKXCTL, AHCLKXCTL] {
            assert_eq!(only(off), 0, "v{v}: external clocks");
        }
        // AXR5 and AXR11 are the only outputs; every clock and frame sync pin is an input
        assert_eq!(only(PDIR), 0x820, "v{v}");
        assert_eq!((only(RTDM), only(XTDM)), (0xFFFF, 0x7_FFFF), "v{v}");
        let serializers = [5, 10, 11].map(|n| only(SRCTL0 + 4 * n) & 3);
        assert_eq!(serializers, [1, 2, 1], "v{v}: transmit, receive, transmit");
    }
}
