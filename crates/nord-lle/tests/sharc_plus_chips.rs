//! FX, PNO and ORG cores run as SHARC+ (`PeriphOpts::sharc_plus`, bean `ns4-zjtq`): the same
//! image booted with and without the flag and driven through the same passes gives the same
//! steps and pc, and differs only by the `SECI` status push (D1232). PNO core 1 and FX core 1
//! take one `SECI` a pass, and its `RTI` costs one more cycle to restore the status stack. FX
//! core 1 keeps `EMUCLK` pass-time statistics in data memory, so those words follow the count.
//!
//! Needs the user's own flat SRAM images (`NS4_LLE_DIR`, layout of `nord_lle::load`); an image
//! that is not there is skipped with a message, the test passes (D20, D128).
//!
//! In the `VERIFIED` comments below the claim is what the assertions read; code addresses and pcs
//! that no assertion reads are context from listings, not verified by the test.
use nord_sharc::core::Core;
use nord_sharc::runner::live_presets::{boot_core, preset_named};
use nord_sharc::runner::pass_sched::{Engine, PassJob};
use nord_sharc::runner::periph_run::PeriphOpts;
use std::path::PathBuf;

const PASSES: u32 = 12;
const DM_WINDOW: std::ops::Range<u32> = 0x8_0000..0xC_0000;

/// The data memory window the firmware uses.
fn dm_words(c: &mut Core) -> Vec<u32> {
    DM_WINDOW.map(|a| c.dm_read(a).unwrap_or(0)).collect()
}

/// `(steps per pass, final pc, cycles, DM)` of [`PASSES`] passes of the image.
fn run(data: &[u8], preset: &str, plus: bool) -> (Vec<u64>, u32, u64, Vec<u32>) {
    let p = preset_named(preset).expect("preset");
    let periph = PeriphOpts {
        epdma: matches!(preset, "pno" | "org" | "org1"),
        sharc_plus: plus,
        ..PeriphOpts::default()
    };
    let core = boot_core(data, &p, &periph).expect("boots");
    assert_eq!(core.sharc_plus, plus);
    let mut job = PassJob::from_preset("t", core, &p, vec![], Engine::Interp);
    let (mut next, mut steps) = (0, Vec::new());
    for n in 0..PASSES {
        job.before_pass(n, &mut next).expect("before_pass");
        let (s, ok) = job.run_pass();
        assert!(ok, "pass {n} did not return to the poll loop");
        steps.push(s);
    }
    let dm = dm_words(&mut job.core);
    (steps, job.core.pc, job.core.cycles(), dm)
}

/// `(address, SHARC+ word minus plain word)` of FX core 1 after [`PASSES`] passes. VERIFIED:
/// the image stores `EMUCLK` at `0xB62A0`/`0xB62A1` (one extra cycle per pass so far) and the
/// minimum and maximum of its differences at `0xB6294..=0xB629E` (one extra cycle in one pass),
/// `sharc-disasm FX/core1_sram.bin 0x242480 0x242640`, `docs/research/fx-dsp-map.md`.
/// Checked by `sharc_plus_changes_only_the_seci_return_cycle_on_the_real_images`.
const FX1_CLOCK_WORDS: &[(u32, u32)] = &[
    (0xB_629C, 1),
    (0xB_629E, 1),
    (0xB_62A0, PASSES),
    (0xB_62A1, PASSES),
];

#[test]
fn sharc_plus_changes_only_the_seci_return_cycle_on_the_real_images() {
    let Some(dir) = std::env::var_os("NS4_LLE_DIR").map(PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_DIR is not set (local firmware images, never in git)");
        return;
    };
    // (image, preset, extra cycles per pass, data words that differ)
    for (file, preset, extra, words) in [
        ("PNO/core1_sram.bin", "pno", 1, &[][..]),
        ("PNO/core2_sram.bin", "org", 0, &[]),
        ("ORG/core2_sram.bin", "org", 0, &[]),
        ("FX/core1_sram.bin", "fx1", 1, FX1_CLOCK_WORDS),
        ("FX/core2_sram.bin", "fx2", 0, &[]),
    ] {
        let Ok(data) = std::fs::read(dir.join(file)) else {
            nord_testskip::skip(format_args!("{file} is not readable"));
            continue;
        };
        let (plain, plus) = (run(&data, preset, false), run(&data, preset, true));
        assert_eq!(plain.0, plus.0, "{file}: steps per pass");
        assert_eq!(plain.1, plus.1, "{file}: final pc");
        assert_eq!(
            plus.2,
            plain.2 + u64::from(extra * PASSES),
            "{file}: cycles"
        );
        let differ: Vec<(u32, u32)> = DM_WINDOW
            .zip(plain.3.iter().zip(&plus.3))
            .filter(|(_, (a, b))| a != b)
            .map(|(addr, (a, b))| (addr, b.wrapping_sub(*a)))
            .collect();
        assert_eq!(differ, words, "{file}: data memory");
    }
}
