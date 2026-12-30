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

/// Repeats the `sharc-pass --lane` Vox run on `PNO core 1` (`docs/research/pno-full-pass.md` s1,
/// s4): every pass writes `2 * FRAMES_PER_PASS` words `[L0, R0, L1, R1]` behind `DM(0xB015B)`
/// (set 2, pair 0) with two distinct time frames per pass.
#[test]
fn pno_core_1_writes_two_distinct_frames_per_pass() {
    use nord_sharc::audio_clock::FRAMES_PER_PASS;
    use nord_sharc::runner::live_presets::{boot_core, pno_preset};
    use nord_sharc::runner::msg::{deliver, parse_script};
    use nord_sharc::runner::pass::{run_pass, PassConfig, PassEnd};
    use nord_sharc::runner::periph_run::PeriphOpts;

    let Some(sram) = file("PNO/core1_sram.bin") else {
        return;
    };
    let preset = pno_preset();
    let mut core = boot_core(&sram, &preset, &PeriphOpts::default()).expect("boot PNO core 1");
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/research/data");
    for name in [
        "pno-pass-install-vox.script",
        "pno-pass-vox-weights-c4e4g4.script",
    ] {
        let text = std::fs::read_to_string(data.join(name)).expect(name);
        for m in parse_script(&text).expect("script") {
            deliver(&mut core, 0, &m).expect("deliver");
        }
    }
    let _ = core.dm_write(0x9_5B42, 1.0f32.to_bits());
    let cfg = PassConfig {
        idle_pc: preset.idle_pc,
        trigger: preset.trigger,
        max_steps: 200_000,
        irq: preset.irq,
    };
    core.set_window_log(Some(0x0A20_0000..0x0A30_0000));
    let mut distinct_pairs = 0;
    let mut non_zero_frames = 0;
    for p in 0..80 {
        let _ = core.dm_write(0xB_0158, if p % 2 == 0 { 0x28AC_01E0 } else { 0x28AC_0000 });
        let r = run_pass(&mut core, &cfg);
        assert_eq!(r.end, PassEnd::Idle, "pass {p}");
        let ptr = core.dm_read(0xB_015B).expect("set 2 pointer");
        let next_ptr = core.dm_read(0xB_015C).expect("set 3 pointer");
        assert!(ptr >= 0x0A20_0000, "unexpected window ptr {ptr:#x}");
        // Three stereo pairs per set: a 4-frame pass would widen this stride past 12 words.
        assert_eq!(
            next_ptr.wrapping_sub(ptr),
            3 * 2 * FRAMES_PER_PASS,
            "pass {p}: set 2 stride ({ptr:#x} -> {next_ptr:#x})"
        );
        let mut words = [0u32; 4];
        let mut hits = [0u32; 4];
        for (a, v) in core.take_window_writes() {
            if let Some(off) = a.checked_sub(ptr).filter(|&o| o < 2 * FRAMES_PER_PASS) {
                words[off as usize] = v;
                hits[off as usize] += 1;
            }
        }
        assert_eq!(
            hits,
            [1, 1, 1, 1],
            "pass {p}: pair 0 words must each be written exactly once"
        );
        let f0 = (words[0], words[1]);
        let f1 = (words[2], words[3]);
        if f0 != (0, 0) && f1 != (0, 0) {
            non_zero_frames += 1;
            if f0 != f1 {
                distinct_pairs += 1;
            }
        }
    }
    assert!(non_zero_frames > 10, "non_zero_frames={non_zero_frames}");
    assert!(
        distinct_pairs > 10,
        "expected two distinct frames per pass, got {distinct_pairs}"
    );
}
