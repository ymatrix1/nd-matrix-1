//! The SY's voice ramp, the only timed behaviour of a sample voice found in the chip: pair block
//! word 2 moves by word 4 once per audio interrupt, between 0 and 1, and scales the voice. A
//! negative pitch entry turns it downwards. Pitch and gain writes take effect at once
//! (`docs/research/sy-pitch-sport3.md` s9).
//!
//! Needs the local SY image (`NS4_LLE_DIR/SY/core1_sram.bin`); prints `SKIPPED` without it.

use super::{exec, script};

/// The committed one-voice sine scenario; its voice reads the table at `DM(0x93580)`.
const SCENARIO: &str = include_str!("../../../../../tools/oracle_scenarios/sy_voice_sine.scn");

/// Interrupts run before the entry is rewritten, and after it.
const BEFORE: usize = 20;
const AFTER: usize = 230;

/// The ramp word and the left output, one value per interrupt, with `entry` written to the
/// voice's table slot after [`BEFORE`] interrupts.
fn run_with(data: &[u8], entry: u32) -> (Vec<f32>, Vec<f32>) {
    let body = "poke 0x92410 0x200\nirq 17\ncapture ramp 0x921a0 1\ncapture L 0x932ca 1\nend\n";
    // no "\n" in the needles: a Windows checkout has CRLF line ends
    let head = &SCENARIO[..SCENARIO.find("loop 240").expect("the scenario's loop")];
    let text = format!("{head}loop {BEFORE}\n{body}poke 0x93580 {entry:#x}\nloop {AFTER}\n{body}");
    let mut runner = exec::Runner::new(data, false);
    runner.exec(&script::parse_script(&text).unwrap()).unwrap();
    let [ramp, left] = ["ramp", "L"].map(|name| {
        let s = runner.render.series.iter().find(|s| s.name == name);
        s.unwrap().samples.clone()
    });
    (ramp, left)
}

#[test]
fn the_scenario_has_the_loop_this_test_replaces() {
    for line in ["loop 240", "poke 0x93580 0x0800"] {
        assert!(SCENARIO.lines().any(|l| l == line), "{line}");
    }
}

#[test]
fn a_negative_entry_fades_the_voice_out_over_215_interrupts() {
    let image = std::env::var_os("NS4_LLE_DIR")
        .map(|d| std::path::PathBuf::from(d).join("SY/core1_sram.bin"));
    let Some(data) = image.and_then(|p| std::fs::read(p).ok()) else {
        nord_testskip::skip("NS4_LLE_DIR not set or without SY/core1_sram.bin");
        return;
    };
    let (ramp, left) = run_with(&data, 0x8800);
    // the first interrupt is one float step short of full
    assert!(
        ramp[1..BEFORE].iter().all(|&r| r == 1.0),
        "full while playing"
    );
    let fade = &ramp[BEFORE..];
    let step = 1.0 - fade[0];
    assert!((step - 1.0 / 215.0).abs() < 1e-6, "step {step}");
    for (n, pair) in fade[..215].windows(2).enumerate() {
        assert!(
            (pair[0] - pair[1] - step).abs() < 1e-6,
            "interrupt {n}: {pair:?}"
        );
    }
    // the 215th interrupt (index 214) leaves a remainder, the 216th ends at zero
    assert!(fade[214] > 0.0, "{}", fade[214]);
    assert!(fade[215..].iter().all(|&r| r == 0.0));
    let sound = &left[BEFORE..];
    assert!(sound[..200].iter().any(|&v| v != 0.0));
    assert!(
        sound[215..].iter().all(|&v| v == 0.0),
        "silent after the fade"
    );

    // an entry of 0 is no release: the ramp stays full and the voice holds its last sample
    let (ramp, left) = run_with(&data, 0);
    assert!(ramp[1..].iter().all(|&r| r == 1.0));
    let held = left[BEFORE + 1];
    assert!(held != 0.0 && left[BEFORE + 1..].iter().all(|&v| v == held));
}
