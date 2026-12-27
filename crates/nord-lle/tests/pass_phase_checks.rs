//! Which ring half a DSP pass uses (bean `ns4-lla4`, `docs/research/dsp-pass-phase.md` s1), read
//! from the listings and descriptor tables of the real images. Local data only (`NS4_LLE_DIR`,
//! layout of `nord_lle::load` with `core1_l2.bin` next to the FX, PNO and ORG images); each test
//! reports a skip (`nord-testskip`) without it.

use nord_lle::fw_route::desc::parse;
use nord_sharc::visa::{listing_line, parcels_le, tile};
use std::path::PathBuf;

/// `(chip, core image, selector word, DMA ADDRSTART register, compare value)`.
const CORES: [(&str, &str, u32, u32, u32); 6] = [
    ("FX", "core1_sram.bin", 0xC_0450, 0x3102_2204, 0x2830_0830),
    ("FX", "core2_sram.bin", 0xC_03D3, 0x3102_2204, 0x2830_0830),
    ("PNO", "core1_sram.bin", 0xB_0158, 0x3102_2084, 0x28AC_01E0),
    ("PNO", "core2_sram.bin", 0xB_2EF3, 0x3102_2084, 0x28AC_01E0),
    ("ORG", "core1_sram.bin", 0xB_2EF3, 0x3102_2104, 0x282C_01E0),
    ("ORG", "core2_sram.bin", 0xB_2EF3, 0x3102_2104, 0x282C_01E0),
];

/// Byte range of the listing that holds the pass routine and the service routines of these images.
const CODE: std::ops::Range<usize> = 0x24_0000..0x26_0000;

fn file(path: &str) -> Option<Vec<u8>> {
    let Some(root) = std::env::var_os("NS4_LLE_DIR").map(PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_DIR is not set (local files, never in git)");
        return None;
    };
    let data = std::fs::read(root.join(path)).ok();
    if data.is_none() {
        nord_testskip::skip(format_args!("{path} is not readable"));
    }
    data
}

fn listing(data: &[u8]) -> Vec<String> {
    let (insns, _) = tile(&parcels_le(&data[CODE]));
    let mut at = CODE.start;
    insns
        .iter()
        .map(|i| {
            let line = listing_line(at, i);
            at += 2 * i.len;
            line
        })
        .collect()
}

/// The pass routine reads the selector, compares it with the first buffer of a receive ring and
/// only then arms the core timer; the one writer of the selector copies that ring's `ADDRSTART`.
#[test]
fn every_strip_core_reads_the_selector_before_it_arms_the_sampling_timer() {
    for (chip, stem, selector, register, ping) in CORES {
        let Some(data) = file(&format!("{chip}/{stem}")) else {
            return;
        };
        let lines = listing(&data);
        let name = format!("{chip} {stem}");
        let find = |needle: &str| -> Vec<usize> {
            (0..lines.len())
                .filter(|&k| lines[k].contains(needle))
                .collect()
        };
        let stores = find(&format!("DM(0x{selector:x}) = R0"));
        assert_eq!(stores.len(), 1, "{name}: {stores:?}");
        assert!(
            lines[stores[0] - 1].ends_with(&format!("R0 = DM(0x{register:x})")),
            "{name}: {}",
            lines[stores[0] - 1]
        );
        let loads = find(&format!("R0 = DM(0x{selector:x})"));
        assert_eq!(loads.len(), 1, "{name}: {loads:?}");
        let load = loads[0];
        assert!(
            lines[load + 1].ends_with(&format!("R1 = 0x{ping:x}")),
            "{name}: {}",
            lines[load + 1]
        );
        let timer = find("TCOUNT = 0x2400");
        assert_eq!(timer.len(), 1, "{name}: {timer:?}");
        assert!(
            (load..load + 32).contains(&timer[0]),
            "{name}: load line {load}, timer line {}",
            timer[0]
        );
    }
}

/// The compare value of each core is a buffer address of a receive descriptor of its chip, and
/// every strip ring unit is one 80 word half, so all sampled rings turn over once per pass.
#[test]
fn every_compare_value_is_the_first_buffer_of_a_receive_ring() {
    for (chip, _, _, _, ping) in CORES {
        let Some(l2) = file(&format!("{chip}/core1_l2.bin")) else {
            return;
        };
        let table = parse(&l2);
        let d = table
            .iter()
            .find(|d| d.addr == ping && d.is_receive())
            .unwrap_or_else(|| panic!("{chip}: no receive descriptor at {ping:#x}"));
        assert_eq!(d.words().len(), 80, "{chip} {ping:#x}");
        let other = table.iter().find(|o| o.at == d.next).expect("ring");
        assert_eq!(other.next, d.at, "{chip}: two halves");
        assert_ne!(other.addr, ping);
    }
}
