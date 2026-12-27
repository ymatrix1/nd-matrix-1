//! Checks of LLE stand-ins against the real DSP images (beans `ns4-llab`, `ns4-lla9`). Local
//! data only: `NS4_LLE_DIR` with the layout of `nord_lle::load`, `NS4_NPNO_DIR` with `.npno`
//! files. Each test prints `skipped` and passes without its data.

use nord_arm::machine::dsp_return::{
    BUSY_STATES, IDLE_MASK, IDLE_STATES, LEAVE_RELEASE_STATES, STATE_BASE, STATE_STRIDE,
};
use nord_lle::load::{periph_for, SLOTS};
use nord_lle::smp_refill::{parse_strokes, stroke_page};
use nord_sharc::core::sdram::Sdram;
use nord_sharc::runner::fx_run::{FxPeer, PeerLaw, FX2, PEER_COUNTER, SELF_COUNTER};
use nord_sharc::runner::live_presets::{boot_core, preset_named};
use nord_sharc::runner::live_sy::{REC_BASE, REC_STRIDE, STAGING_FIELD, STAGING_WORDS};
use nord_sharc::runner::msg::{parse_msg_text, Msg};
use nord_sharc::runner::pass::run_pass;
use nord_sharc::runner::pass_sched::{Engine, PassJob};
use std::path::PathBuf;

/// Idle passes of the access census after the messages.
const IDLE_PASSES: u32 = 10_000;
/// Multiprocessor normal-word aliases of the two cores' L1 (`cces-archdef-check.md`).
const MP_L1: std::ops::Range<u32> = 0x0A00_0000..0x0B00_0000;
/// Byte-addressed system space: L2, core aliases and peripheral registers.
const SYSTEM: std::ops::Range<u32> = 0x2000_0000..0x3200_0000;
/// SY release mask (`dsp_return.rs` keeps it private).
const RELEASE_MASK: u32 = 0x9219A;

#[track_caller]
fn dir(var: &str) -> Option<PathBuf> {
    let d = std::env::var_os(var).map(PathBuf::from);
    if d.is_none() {
        nord_testskip::skip(format_args!("{var} is not set (local files, never in git)"));
    }
    d
}

#[track_caller]
fn image(file: &str) -> Option<Vec<u8>> {
    let path = dir("NS4_LLE_DIR")?.join(file);
    let data = std::fs::read(&path).ok();
    if data.is_none() {
        nord_testskip::skip(format_args!("{} is not readable", path.display()));
    }
    data
}

fn job(data: &[u8], preset: &str, msgs: Vec<Msg>) -> PassJob {
    let p = preset_named(preset).unwrap();
    let core = boot_core(data, &p, &periph_for(preset)).expect("the image boots");
    PassJob::from_preset(preset, core, &p, msgs, Engine::Interp)
}

/// Puts a header word the unpacker accepts into the staging buffer of voice `k`, once the prepare
/// state has given it one. This test loads no sample flash, and on a buffer of zeros the unpacker
/// never returns from the audio interrupt.
///
/// ASSUMED (D111): the word is control flow only, the former `STAGING_FILL` of the live model.
fn feed_staging(j: &mut PassJob, k: u32) {
    let base = j
        .core
        .dm_read(REC_BASE + REC_STRIDE * k + STAGING_FIELD)
        .unwrap();
    if base != 0 {
        for w in 0..STAGING_WORDS {
            j.core.dm_write(base + w, (14 << 19) | 0x40).unwrap();
        }
    }
}

/// `(idle, release)` bit of voice `k` after `passes` more passes.
fn bits(j: &mut PassJob, next: &mut usize, pass: &mut u32, passes: u32, k: u32) -> (u32, u32) {
    for _ in 0..passes {
        j.before_pass(*pass, next).unwrap();
        feed_staging(j, k);
        assert!(j.run_pass().1, "pass {pass}");
        *pass += 1;
    }
    let bit = |j: &mut PassJob, base: u32| (j.core.dm_read(base + k / 32).unwrap() >> (k % 32)) & 1;
    (bit(j, IDLE_MASK), bit(j, RELEASE_MASK))
}

#[test]
fn the_sy_voice_masks_follow_the_state_messages() {
    let Some(data) = image("SY/core1_sram.bin") else {
        return;
    };
    let [prepare, go] = BUSY_STATES;
    assert!(IDLE_STATES.iter().all(|s| LEAVE_RELEASE_STATES.contains(s)));
    assert!(LEAVE_RELEASE_STATES.contains(&go));
    for k in [0, 33, 55] {
        // every state the model treats as leaving the release state: go, reset, idle
        for second in LEAVE_RELEASE_STATES {
            let word1 = STATE_BASE + STATE_STRIDE * k;
            let msg = |pass, word2| Msg { pass, word1, word2 };
            let mut j = job(&data, "sy", vec![msg(2, prepare), msg(20, second)]);
            let (mut next, mut pass) = (0, 0);
            assert_eq!(bits(&mut j, &mut next, &mut pass, 2, k), (1, 0), "boot");
            assert_eq!(bits(&mut j, &mut next, &mut pass, 18, k), (0, 1), "prepare");
            // go: idle stays clear; all three clear the release bit
            let want = if second == go { (0, 0) } else { (1, 0) };
            let got = bits(&mut j, &mut next, &mut pass, 20, k);
            assert_eq!(got, want, "voice {k}, state {second:#x}");
        }
        assert!(IDLE_STATES
            .iter()
            .chain([&go])
            .all(|s| LEAVE_RELEASE_STATES.contains(s)));
    }
}

#[test]
fn fx_core2_follows_the_counter_of_the_real_core1() {
    let (Some(one), Some(two)) = (image("FX/core1_sram.bin"), image("FX/core2_sram.bin")) else {
        return;
    };
    let mut core1 = job(&one, "fx1", vec![]);
    let preset = preset_named("fx2").unwrap();
    let mut core2 = boot_core(&two, &preset, &periph_for("fx2")).unwrap();
    let mut law = FxPeer::with_law(PeerLaw::Core1);
    let mut next = 0;
    for p in 0..64 {
        core1.before_pass(p, &mut next).unwrap();
        assert!(core1.run_pass().1);
        let counter = core1.core.dm_read(SELF_COUNTER).unwrap();
        assert_eq!(counter, law.counter(), "pass {p}: Core1 against the law");
        // only the peer word: Core2 keeps its own counter
        law.before_pass(&mut core2);
        core2.preset_device(PEER_COUNTER, counter);
        let report = run_pass(&mut core2, &FX2.config());
        assert_eq!(format!("{:?}", report.end), "Idle", "pass {p}");
        assert_eq!(core2.dm_read(SELF_COUNTER), Ok(counter), "pass {p}");
    }
}

#[test]
fn parse_strokes_reads_every_local_npno() {
    let Some(dir) = dir("NS4_NPNO_DIR") else {
        return;
    };
    let (mut files, mut strokes) = (0, 0);
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "npno") {
            continue;
        }
        let data = std::fs::read(&path).unwrap();
        let parsed = parse_strokes(&data).expect("the header parses");
        assert!(!parsed.is_empty());
        let mut previous = 0;
        for s in &parsed {
            assert!(stroke_page(s).is_some(), "{}: off the grid", s.index);
            assert!(s.offset > previous && (s.offset as usize) < data.len());
            previous = s.offset;
        }
        files += 1;
        strokes += parsed.len();
    }
    assert!(files > 0, "no .npno in {}", dir.display());
    eprintln!("files={files} strokes={strokes}");
}

/// Prints every register and device word each DSP slot touches from boot through the idle passes,
/// plus the passes of `NS4_LLE_MSGS/<node>.msgs` when that directory is set
/// (`lle_engine_run --dump-msgs`), and checks that the
/// FX, PNO and ORG cores reach no external memory outside the delay window
/// (`lle_engine_run --dump-msgs`).
#[test]
fn every_slot_runs_under_the_access_census() {
    let Some(root) = dir("NS4_LLE_DIR") else {
        return;
    };
    let msgs = std::env::var_os("NS4_LLE_MSGS").map(PathBuf::from);
    for (_, _, chip, file, preset, name) in SLOTS {
        let Ok(data) = std::fs::read(root.join(chip).join(file)) else {
            nord_testskip::skip(format_args!("{name}"));
            continue;
        };
        let p = preset_named(preset).unwrap();
        let mut periph = periph_for(preset);
        periph.census = true;
        let core = boot_core(&data, &p, &periph).unwrap();
        let queued = msgs.as_ref().map_or_else(Vec::new, |d| {
            let text = std::fs::read_to_string(d.join(format!("{name}.msgs"))).unwrap();
            parse_msg_text(&text).unwrap()
        });
        // the dumps carry the engine's pass numbers; then enough idle passes for every delay line
        // pointer to wrap (a `0x5000` word line at 8 words per pass wraps in 2,560)
        let passes = queued.last().map_or(0, |m| m.pass) + IDLE_PASSES;
        let mut j = PassJob::from_preset(name, core, &p, queued, Engine::Interp);
        let mut next = 0;
        for k in 0..passes {
            let _ = j.before_pass(k, &mut next);
            let (steps, idle) = j.run_pass();
            assert!(idle, "{name}: pass {k} after {steps} steps");
        }
        let log = j.core.access_log().expect("census is on");
        let (window, other): (Vec<u32>, Vec<u32>) = log
            .entries()
            .map(|(a, _)| a)
            .partition(|&a| Sdram::contains(a));
        let addresses: Vec<String> = other.iter().map(|a| format!("{a:x}")).collect();
        eprintln!(
            "{name}: {} addresses: {}",
            addresses.len(),
            addresses.join(" ")
        );
        eprintln!(
            "{name}: delay window: {} words, {:x?}..={:x?}",
            window.len(),
            window.first(),
            window.last()
        );
        // the window bound of `sdram.rs`: an external address of the 2157x chips is the window, the
        // other core's L1 (multiprocessor words) or the byte-addressed system space
        if ["fx1", "fx2", "pno1", "pno2", "org1", "org2"].contains(&name) {
            let outside: Vec<_> = other
                .iter()
                .filter(|&&a| a >= 0x20_0000 && !MP_L1.contains(&a) && !SYSTEM.contains(&a))
                .collect();
            assert!(
                outside.is_empty(),
                "{name}: outside the window {outside:x?}"
            );
        }
    }
}
