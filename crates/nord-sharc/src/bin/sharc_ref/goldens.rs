//! The golden words of `crates/nord-core/tests/support/{stage_b,sy_voice}_golden.rs` against a
//! fresh run of the SY1SY2 image on the SHARC core: the committed scenarios are replayed and every
//! embedded word must come out bit for bit.
//!
//! Needs the local SY image (`NS4_LLE_DIR/SY/core1_sram.bin`); prints `SKIPPED` without it.

use super::{exec, script};

#[path = "../../../../nord-core/tests/support/stage_b_golden.rs"]
mod stage_b;
#[path = "../../../../nord-core/tests/support/sy_voice_golden.rs"]
mod sy_voice;

const STAGE_B: &str = include_str!("../../../../../tools/oracle_scenarios/sy_stage_b_golden.scn");
const VOICE: &str = include_str!("../../../../../tools/oracle_scenarios/sy_voice_hash.scn");
/// Position word of the voice record (`rec + 0x2B`).
const POS_ADDR: u32 = 0x9242B;

fn sy_image() -> Option<Vec<u8>> {
    let path = std::env::var_os("NS4_LLE_DIR")
        .map(|d| std::path::PathBuf::from(d).join("SY/core1_sram.bin"));
    let data = path.and_then(|p| std::fs::read(p).ok());
    if data.is_none() {
        nord_testskip::skip("NS4_LLE_DIR not set or without SY/core1_sram.bin");
    }
    data
}

fn run(data: &[u8], text: &str) -> exec::Runner {
    let mut runner = exec::Runner::new(data, false);
    runner.exec(&script::parse_script(text).unwrap()).unwrap();
    runner
}

fn words(runner: &exec::Runner, name: &str) -> Vec<u32> {
    let series = runner.render.series.iter().find(|s| s.name == name);
    series
        .unwrap()
        .samples
        .iter()
        .map(|v| v.to_bits())
        .collect()
}

/// One kernel-table entry per `(kernel, tap, phase)`, measured as `sy_stage_b_kernel.scn` does:
/// a unit impulse at frame `tap` and one Stage B call at position `phase << 17`.
fn kernel_scenario(entries: &[(usize, usize, usize)]) -> String {
    let mut text = String::from(
        "warmup 0x1c0b2d 100000 flag12=1\nfill 0xC0000 128 zero stride=2\n\
         fill 0xC0001 128 zero stride=2\nvoice 0 stage_b=on gain=1.0 step=0 pos=0\n",
    );
    for &(k, tap, phase) in entries {
        let (at, pos, ptr) = (0xC0000 + 2 * tap, phase << 17, 0xE3400 + 0xC00 * k);
        text += &format!(
            "poke {at:#x} f1.0\nvoice 0 pos={pos} kernel_ptr={ptr}\npoke 0x932ca 0\n\
             run 0x1c0758 100000\ncapture k 0x932ca 1\npoke {at:#x} 0\n"
        );
    }
    text
}

#[test]
fn the_stage_b_golden_frames_are_what_the_firmware_renders() {
    let Some(data) = sy_image() else { return };
    let runner = run(&data, STAGE_B);
    assert_eq!(words(&runner, "L"), stage_b::ORACLE_L);
    assert_eq!(words(&runner, "R"), stage_b::ORACLE_R);
}

#[test]
fn the_stage_b_golden_weights_are_the_firmware_table() {
    let Some(data) = sy_image() else { return };
    let mut entries = Vec::new();
    let mut want = Vec::new();
    for (phase, weights) in [
        (76, stage_b::ORACLE_WEIGHTS_PHASE_76),
        (204, stage_b::ORACLE_WEIGHTS_PHASE_204),
    ] {
        for (tap, word) in weights.into_iter().enumerate() {
            entries.push((2, tap, phase));
            want.push(word);
        }
    }
    for (k, tap, phase, word) in stage_b::ORACLE_TABLE_SAMPLES {
        entries.push((k, tap, phase));
        want.push(word);
    }
    let runner = run(&data, &kernel_scenario(&entries));
    assert_eq!(words(&runner, "k"), want);
}

#[test]
fn the_sy_voice_golden_words_are_what_the_firmware_computes() {
    let Some(data) = sy_image() else { return };
    // also read the position word right after the prepare interrupt
    let at = VOICE.find("fill 0xC0000").expect("the scenario's fills");
    let text = format!(
        "{}capture start_pos {POS_ADDR:#x} 1\n{}",
        &VOICE[..at],
        &VOICE[at..]
    );
    let runner = run(&data, &text);
    // `START_POS` of `crates/nord-core/tests/oracle_sy_voice.rs`
    assert_eq!(words(&runner, "start_pos"), [0xFB00_0000]);
    assert_eq!(words(&runner, "L"), sy_voice::ORACLE_L);
    assert_eq!(words(&runner, "R"), sy_voice::ORACLE_R);
    assert_eq!(words(&runner, "gainL"), sy_voice::ORACLE_GAIN_L);
    assert_eq!(words(&runner, "gainR"), sy_voice::ORACLE_GAIN_R);
    assert_eq!(words(&runner, "step"), sy_voice::ORACLE_STEP);
}
