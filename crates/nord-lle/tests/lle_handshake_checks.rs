//! DSP side handshakes on the real images (bean `ns4-lla9`): who writes the FX ping selectors, and
//! what the range completion count `DM(0x3E021)` changes on ORG Core2. Local data only
//! (`NS4_LLE_DIR`, layout of `nord_lle::load`; `NS4_LLE_MSGS` for the message dumps of
//! `lle_engine_run --dump-msgs`); each test reports a skip (`nord-testskip`) without it.

use nord_lle::load::periph_for;
use nord_sharc::runner::live_presets::{boot_core, preset_named};
use nord_sharc::runner::msg::{parse_msg_text, Msg};
use nord_sharc::runner::pass_sched::{Engine, PassJob};
use nord_sharc::visa::{listing_line, parcels_le, tile};
use std::path::PathBuf;

const COUNT: u32 = 0x3_E021;
/// SRAM words of the four L1 blocks and what lies between them.
const SRAM: std::ops::Range<u32> = 0x9_0000..0xE_4000;

#[track_caller]
fn image(file: &str) -> Option<Vec<u8>> {
    let Some(root) = std::env::var_os("NS4_LLE_DIR").map(PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_DIR is not set (local files, never in git)");
        return None;
    };
    let data = std::fs::read(root.join(file)).ok();
    if data.is_none() {
        nord_testskip::skip(format_args!("{file} is not readable"));
    }
    data
}

#[test]
fn each_fx_ping_selector_has_one_writer_that_copies_the_dma_start_address() {
    for (file, selector) in [
        ("FX/core1_sram.bin", "c0450"),
        ("FX/core2_sram.bin", "c03d3"),
    ] {
        let Some(data) = image(file) else {
            return;
        };
        let (from, to) = (0x24_0000, 0x2C_0000);
        let (insns, _) = tile(&parcels_le(&data[from..to]));
        let mut at = from;
        let lines: Vec<String> = insns
            .iter()
            .map(|i| {
                let line = listing_line(at, i);
                at += 2 * i.len;
                line
            })
            .collect();
        let store = format!("DM(0x{selector}) = ");
        let writers: Vec<usize> = (0..lines.len())
            .filter(|&k| lines[k].contains(&store))
            .collect();
        assert_eq!(writers.len(), 1, "{file}: {writers:?}");
        let (source, write) = (&lines[writers[0] - 1], &lines[writers[0]]);
        assert!(source.ends_with("R0 = DM(0x31022204)"), "{source}");
        assert!(write.ends_with(&format!("{store}R0")), "{write}");
        eprintln!("{file}:\n  {source}\n  {write}");
    }
}

/// The only words a count of 2 may move against 1 (`lle-image-checks.md` s7).
const CYCLE_STATISTICS: std::ops::RangeInclusive<u32> = 0xC_2C6C..=0xC_2C83;

/// Result of 316 ORG Core2 passes with the completion count word fixed: SRAM, the pass that did
/// not return (if any), and the instructions of each pass that read the word.
struct Run {
    words: Vec<u32>,
    stopped: Option<u32>,
    read_passes: Vec<(u32, u64)>,
}

fn run_with_count(data: &[u8], count: u32, msgs: &[Msg]) -> Run {
    let preset = preset_named("org").unwrap();
    let mut periph = periph_for("org");
    periph.epdma = false;
    periph.census = true;
    let mut core = boot_core(data, &preset, &periph).unwrap();
    // an IOP word: `preset_device` does not reach it, a plain store does
    core.dm_write(COUNT, count).unwrap();
    let mut job = PassJob::from_preset("org2", core, &preset, msgs.to_vec(), Engine::Interp);
    let (mut next, mut read_passes, mut reads, mut stopped) = (0, Vec::new(), 0, None);
    for pass in 0..316 {
        job.before_pass(pass, &mut next).unwrap();
        let (steps, idle) = job.run_pass();
        let log = job.core.access_log().expect("census is on");
        let now = log
            .entries()
            .find(|(a, _)| *a == COUNT)
            .map_or(0, |(_, a)| a.reads);
        if now != reads {
            read_passes.push((pass, steps));
            reads = now;
        }
        if !idle {
            stopped = Some(pass);
            break;
        }
    }
    let words = SRAM.map(|a| job.core.dm_read(a).unwrap()).collect();
    Run {
        words,
        stopped,
        read_passes,
    }
}

#[test]
fn the_completion_count_moves_only_a_few_words_on_org_core2() {
    let Some(data) = image("ORG/core2_sram.bin") else {
        return;
    };
    let Some(dir) = std::env::var_os("NS4_LLE_MSGS").map(PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_MSGS is not set (without messages the word is never read)");
        return;
    };
    let text = std::fs::read_to_string(dir.join("org2.msgs")).unwrap();
    let msgs = parse_msg_text(&text).unwrap();
    let one = run_with_count(&data, 1, &msgs);
    assert_eq!(one.stopped, None);
    eprintln!("count 1: (pass, steps) {:?}", one.read_passes);
    let first = one
        .read_passes
        .first()
        .expect("the dump makes the image read the count")
        .0;
    for count in [0, 2] {
        let run = run_with_count(&data, count, &msgs);
        eprintln!(
            "count {count}: stopped {:?}, (pass, steps) {:?}",
            run.stopped, run.read_passes
        );
        // the core model faults on a hardware loop loaded with 0
        assert_eq!(run.stopped, (count == 0).then_some(first), "count {count}");
        if count == 0 {
            continue;
        }
        let changed: Vec<(u32, String)> = SRAM
            .zip(one.words.iter().zip(&run.words))
            .filter(|(_, (a, b))| a != b)
            .map(|(at, (a, b))| (at, format!("{at:x}: {a:x} -> {b:x}")))
            .collect();
        assert!(
            changed.iter().all(|(at, _)| CYCLE_STATISTICS.contains(at)),
            "a word outside the cycle statistics moved: {changed:?}"
        );
        eprintln!(
            "count {count}: {} words changed: {changed:?}",
            changed.len()
        );
    }
}
