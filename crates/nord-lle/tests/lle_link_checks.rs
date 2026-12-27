//! The ARM to DSP write link on the real DSP images (bean `ns4-lla6`): the Core1 boot of the FX,
//! PNO and ORG chips, run on the core model with the ADSP-2157x peripherals, then one 3-word frame
//! on the LP1 link port. Local data only (`NS4_LLE_DIR`, layout of `nord_lle::load`); the test
//! prints `skipped` and passes without it.

use nord_lle::load::{periph_for, SLOTS};
use nord_sharc::core::Core;
use nord_sharc::runner::live_presets::preset_named;
use std::path::PathBuf;

/// SEC source of the LP1 RX DMA done interrupt (`docs/research/periph-header-check.md`).
const LP1_SEC_ID: u32 = 79;
/// L2 RAM base of the loader view; `core1_l2.bin` starts there.
const L2_BASE: u32 = 0x2000_0000;
/// A poked system address: word `0x39` of ORG strip 0 as the ARM names it (Core1 L1 window). The
/// core model keeps a system address as its own device word; the engine maps it to the L1 word.
const FRAME_ADDRESS: u32 = 0x2838_00E4;
const FRAME_VALUE: u32 = 0x3F80_0000;

#[test]
fn a_three_word_frame_lands_by_dma_without_an_interrupt() {
    let Some(root) = std::env::var_os("NS4_LLE_DIR").map(PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_DIR is not set (local files, never in git)");
        return;
    };
    let mut checked = 0;
    for (_, core_no, chip, file, preset_name, name) in SLOTS {
        if core_no != 1 || !["fx1", "pno1", "org1"].contains(&name) {
            continue;
        }
        let (Ok(data), Ok(l2)) = (
            std::fs::read(root.join(chip).join(file)),
            std::fs::read(root.join(chip).join("core1_l2.bin")),
        ) else {
            nord_testskip::skip(format_args!("{name}"));
            continue;
        };
        let p = preset_named(preset_name).unwrap();
        let mut core = Core::new(&data);
        periph_for(preset_name).attach(&mut core);
        core.enable_sc57x(0);
        core.sc57x().unwrap().l2.load(L2_BASE, &l2);
        core.pc = p.entry;
        core.set_flag_input(1, p.flag1);
        for &(a, v) in &p.devs {
            core.preset_device(a, v);
        }
        assert!(core.run(p.boot).is_none(), "{name}: boot faulted");

        let cfg = core.dm_read(0x30FF_F088).unwrap();
        // enabled, and no interrupt on count (`CFG` bits 21:20 clear)
        assert_eq!(
            (cfg & 1, (cfg >> 20) & 3),
            (1, 0),
            "{name}: LP1 cfg {cfg:#x}"
        );
        assert_eq!(core.dm_read(FRAME_ADDRESS), Ok(0), "{name}");
        let pc = core.pc;
        core.sc57x_feed_lp1(&[FRAME_ADDRESS, 0, FRAME_VALUE]);
        // the store is there before the core has executed anything
        assert_eq!(
            core.dm_read(FRAME_ADDRESS),
            Ok(FRAME_VALUE),
            "{name}: not delivered"
        );
        assert_eq!(core.pc, pc, "{name}");
        assert_ne!(core.dm_read(0x3108_945C), Ok(LP1_SEC_ID), "{name}");
        assert!(core.sc57x().unwrap().lp1.rx.is_empty(), "{name}");
        eprintln!("{name}: LP1 cfg {cfg:#x}, frame stored by DMA, 0 SHARC instructions");
        checked += 1;
    }
    eprintln!("cores checked: {checked}");
}
