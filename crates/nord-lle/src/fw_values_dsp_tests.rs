//! Addresses the host side of the engine holds for the DSP and PRU sides, compared with the real
//! images: the running FX, SY and tone cores, their SPORT descriptors and static data, and what
//! the booted ARM writes into the EDMA sets and the PRU.
//!
//! Needs local, never committed images (D20, D128): `NS4_LLE_DIR` with the layout of
//! [`crate::load`] including the `core1_l2.bin` files. Without the variable every test prints
//! `SKIPPED`; with it, a missing file fails.

use crate::arm::{Arm0, ArmHost};
use crate::fw_route::desc::{parse, Desc};
use crate::fw_route::{self, sy};
use crate::load::periph_for;
use crate::{fx_fir, pru, strip_tx, sy_pitch};
use nord_sharc::core::Core;
use nord_sharc::runner::live_presets::{boot_core, preset_named};
use nord_sharc::runner::pass_sched::{Engine, PassJob};
use std::collections::BTreeSet;

#[track_caller]
fn read(file: &str) -> Option<Vec<u8>> {
    let Some(dir) = std::env::var_os("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return None;
    };
    let path = std::path::Path::new(&dir).join(file);
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

fn job(file: &str, preset: &str) -> Option<PassJob> {
    let data = read(file)?;
    let p = preset_named(preset).expect("preset");
    let core = boot_core(&data, &p, &periph_for(preset)).expect("the image boots");
    Some(PassJob::from_preset(
        preset,
        core,
        &p,
        vec![],
        Engine::Interp,
    ))
}

fn passes(job: &mut PassJob, n: u32) {
    let mut next = 0;
    for pass in 0..n {
        job.before_pass(pass, &mut next).expect("before_pass");
        assert!(job.run_pass().1, "pass {pass}");
    }
}

fn dm(core: &mut Core, at: u32) -> u32 {
    core.dm_read(at).expect("mapped")
}

#[test]
fn the_fx_cores_keep_the_strip_and_output_pointers_the_router_reads() {
    let (Some(mut one), Some(mut two)) = (
        job("FX/core1_sram.bin", "fx1"),
        job("FX/core2_sram.bin", "fx2"),
    ) else {
        return;
    };
    one.core.rwatch = strip_tx::STRIP_DEFAULT;
    one.core.rwatch_len = 0x200;
    one.core.rwatch_on = true;
    one.core.watch_limit = 100_000;
    passes(&mut one, 4);
    passes(&mut two, 4);
    for core in [&mut one.core, &mut two.core] {
        assert_eq!(dm(core, fw_route::STRIP_PTR), strip_tx::STRIP_DEFAULT);
        assert_eq!(dm(core, strip_tx::STRIP_PTR), strip_tx::STRIP_DEFAULT);
    }
    let read: BTreeSet<u32> = one.core.rwatch_hits.iter().map(|h| h.1).collect();
    let end = strip_tx::STRIP_DEFAULT + fw_route::STRIP_WORDS;
    assert!(
        read.contains(&(end - 1)) && !read.contains(&end),
        "strip end"
    );
    // FX core 2's output pointer: a global address inside FX core 1's output block
    let out = dm(&mut two.core, fw_route::FX2_OUT_PTR) - fw_route::CORE1_GLOBAL;
    let block = nord_sharc::runner::fx_run::FX2;
    assert!((0xB_00C8..0xB_00D0).contains(&out), "{out:#x} {block:?}");
    assert_eq!(out % fw_route::FX2_OUT_WORDS, 0);
}

#[test]
fn the_fx_images_hold_the_fir_chain_heads_and_core_2_reads_core_1s_counter() {
    let (Some(one), Some(two)) = (read("FX/core1_sram.bin"), read("FX/core2_sram.bin")) else {
        return;
    };
    // static data word 0xB0D15 of each image: the last TCB's link, naming the other core's head
    let word = |image: &[u8]| {
        let at = 4 * 0xB_0D15;
        u32::from_le_bytes(image[at..at + 4].try_into().expect("word"))
    };
    assert_eq!(word(&one), fx_fir::HEAD_CORE1);
    assert_eq!(word(&two), fx_fir::HEAD_CORE2);
    let mut j = job("FX/core2_sram.bin", "fx2").expect("present");
    let peer = 0x1230;
    j.core.preset_device(fx_fir::PEER_COUNT, peer);
    j.core
        .dm_write(fx_fir::PASS_COUNT, (peer & 7) + 1)
        .expect("mapped");
    assert!(j.run_pass().1);
    assert_eq!(dm(&mut j.core, fx_fir::PASS_COUNT), peer);
}

#[test]
fn the_sy_keeps_its_frame_pointer_and_the_start_up_checks_accept_the_image() {
    let Some(mut j) = job("SY/core1_sram.bin", "sy") else {
        return;
    };
    sy::check_tx(&mut j.core).expect("transmit descriptors");
    sy_pitch::check_rx(&mut j.core).expect("pitch rings");
    passes(&mut j, 4);
    let frame = dm(&mut j.core, sy::FRAME_PTR);
    assert!(sy::FRAMES.contains(&frame), "{frame:#x}");
}

/// `(receive, core, first word, words)` of every 1D descriptor of an image directory.
fn units(dir: &str) -> Option<Vec<(bool, usize, u32, usize)>> {
    let descs: Vec<Desc> = parse(&read(&format!("{dir}/core1_l2.bin"))?);
    Some(
        descs
            .iter()
            .filter(|d| !d.is_2d())
            .filter_map(|d| {
                let words = d.words();
                let &(core, first) = words.first()?;
                Some((d.is_receive(), core, first, words.len()))
            })
            .collect(),
    )
}

#[test]
fn the_pru_buffers_are_the_fx_descriptors_and_line_pointers() {
    let Some(fx) = units("FX") else { return };
    for (core, buffers) in pru::TAP_BUFFERS.into_iter().enumerate() {
        let words = if core == 0 {
            pru::HALF_WORDS as usize
        } else {
            21
        };
        // ping and pong of the first frame, then of the second
        for at in buffers {
            assert!(fx.contains(&(true, core, at, words)), "rx {core} {at:#x}");
        }
    }
    for at in pru::LINE_BUFFERS {
        for frame in [at, at + pru::SECOND_LINE] {
            let words = pru::LINE_WORDS as usize;
            assert!(fx.contains(&(false, 0, frame, words)), "tx {frame:#x}");
        }
    }
    for (core, (file, preset)) in [("FX/core1_sram.bin", "fx1"), ("FX/core2_sram.bin", "fx2")]
        .into_iter()
        .enumerate()
    {
        let mut j = job(file, preset).expect("present");
        passes(&mut j, 2);
        let pointer = dm(&mut j.core, pru::LINE_POINTER[core]);
        assert!(pru::LINE_BUFFERS.contains(&pointer), "{pointer:#x}");
    }
}

#[test]
fn the_pitch_words_leave_the_voice_cores_from_the_two_transmit_buffers() {
    let (Some(pno), Some(org)) = (units("PNO"), units("ORG")) else {
        return;
    };
    for at in sy_pitch::TX_BUFFERS {
        assert!(pno.contains(&(false, 1, at, 40)), "pno2 {at:#x}");
        assert!(org.contains(&(false, 0, at, 16)), "org1 {at:#x}");
        assert!(org.contains(&(false, 1, at, 24)), "org2 {at:#x}");
    }
    for (file, preset) in [
        ("PNO/core2_sram.bin", "org"),
        ("ORG/core1_sram.bin", "org1"),
        ("ORG/core2_sram.bin", "org"),
    ] {
        let mut j = job(file, preset).expect("present");
        passes(&mut j, 2);
        let pointer = dm(&mut j.core, sy_pitch::TX_BUFFER_PTR);
        assert!(
            sy_pitch::TX_BUFFERS.contains(&pointer),
            "{file}: {pointer:#x}"
        );
    }
}

#[test]
fn the_booted_arm_sets_up_the_pru_the_model_stands_for() {
    let (Some(code), Some(sram)) = (read("arm/bank0_CODE.bin"), read("arm/bank0_SRAM.bin")) else {
        return;
    };
    let ee = read("arm/eeprom-blank.bin").expect("present");
    let mut a = Arm0::boot(&code, &sram, Some(&ee)).expect("boot");
    for _ in 0..100 {
        a.tick().expect("tick");
    }
    let m = &mut a.machine;
    // the program
    let last = pru::ARM_CODE + 4 * pru::CODE_WORDS;
    assert_ne!(m.read32(last - 4), 0);
    assert_eq!(m.read32(last), 0);
    // EDMA parameter sets: `[opt, src, b|a count, dst, ...]`
    let set = |m: &mut nord_arm::machine::Machine, n: u32| -> [u32; 4] {
        std::array::from_fn(|i| m.read32(0x01C0_4000 + 32 * n + 4 * i as u32))
    };
    let (first, second) = (set(m, 126), set(m, 127));
    assert_eq!(2 * (second[3] - first[3]) as usize, pru::RING_BYTES);
    assert_eq!(first[3], m.read32(pru::ARM_DATA), "ring base");
    // one ring slot per frame: `LINE_WORDS` words for each FX core
    assert_eq!(set(m, 2)[2] & 0xFFFF, 2 * 4 * pru::LINE_WORDS);
    for n in [3, 124, 125] {
        assert_eq!(
            (set(m, n)[2] & 0xFFFF) as usize,
            pru::FRAME_BYTES,
            "set {n}"
        );
    }
    assert_eq!(pru::FRAME_BYTES, 2 * 4 * pru::HALF_WORDS as usize);
    // the flags of the ten unit records (`pru/tests.rs` uses the same values)
    let flags: [u32; 10] =
        std::array::from_fn(|u| m.read32(pru::ARM_DATA + 8 + 12 * u as u32 + 8) >> 16);
    assert_eq!(flags, pru::UNIT_FLAGS);
}

/// The SMP image's own data holds the transfer descriptors of the filtered layer outputs.
#[test]
fn the_smp_descriptors_name_the_tap_as_the_output_of_the_layer_0_filters() {
    let Some(image) = read("SMP/core1_sram.bin") else {
        return;
    };
    let words: Vec<u32> = image
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let tap = crate::golden::fw::SMP_FILTER_TAP.addr;
    // (coefficient buffer, output word) of layer 0, left and right
    for pair in [[0xB_2073, tap], [0xB_20C7, tap + 1]] {
        assert!(words.windows(2).any(|w| w == pair), "{pair:x?}");
    }
}

#[test]
fn the_tone_images_point_their_wavetable_at_the_l2_word_the_router_computes() {
    use crate::route::{classify, Dest};
    let message = nord_arm::machine::system::Message {
        path: 2,
        comm: 2,
        // the first L2 byte of the boot copy (`synth-stage-models-12.md` s1)
        word1: 0x200C_0000,
        word2: 0,
        pc: 0,
        age: 0,
    };
    let Dest::L2 { word, .. } = classify(&message) else {
        panic!("not an L2 store")
    };
    for file in ["PNO/core2_sram.bin", "ORG/core2_sram.bin"] {
        let Some(image) = read(file) else { return };
        let at = 4 * 0xC_15A5;
        let pointer = u32::from_le_bytes(image[at..at + 4].try_into().expect("word"));
        assert_eq!(pointer, word, "{file}");
    }
}

#[test]
fn the_fx_strip_descriptors_are_three_overlapping_blocks() {
    let Some(l2) = read("FX/core1_l2.bin") else {
        return;
    };
    let descs = parse(&l2);
    let strips: BTreeSet<(u32, usize)> = descs
        .iter()
        .filter(|d| d.is_2d() && d.is_receive())
        .filter_map(|d| {
            let words = d.words();
            Some((words.first()?.1, words.len()))
        })
        .filter(|&(at, _)| at >= strip_tx::STRIP_DEFAULT)
        .collect();
    let want: BTreeSet<(u32, usize)> = (0..3)
        .map(|k| {
            let at = strip_tx::STRIP_DEFAULT + k * strip_tx::BLOCK_STRIDE;
            (at, strip_tx::BLOCK_WORDS as usize)
        })
        .collect();
    assert_eq!(strips, want);
}

#[test]
fn pno_core_1_writes_the_other_core_through_the_window() {
    let Some(mut j) = job("PNO/core1_sram.bin", "pno") else {
        return;
    };
    j.core.set_window_log(Some(fw_route::WINDOW));
    passes(&mut j, 2);
    assert!(!j.core.take_window_writes().is_empty());
}
