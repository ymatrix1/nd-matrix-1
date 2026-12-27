//! The SY plays the loop of a sample stroke from its own chain stream: the level decays from the
//! loop start and the ring runs over the loop end without a cross-fade
//! (`docs/research/synth-sample-loop-words.md`). Needs the local images (`NS4_LLE_DIR`) with the
//! sample of the factory program "Acoustic Guitar" as `arm/sample.nsmp4` and that program as
//! `arm/eeprom-sample.bin`; prints `SKIPPED` without the images.

use std::path::{Path, PathBuf};

use nord_core::cbin::sample::{decode_nsmp_stk_payload, parse_nsmp_chunks};
use nord_core::lle_io::LleInput;
use nord_core::synth::SynthSampleSound;
use nord_lle::engine::{LleEngine, Precision};
use nord_lle::golden::fw::{dir_from_env, FirmwareWorld};
use nord_lle::golden::scenario::find;
use nord_lle::golden::world::World;
use nord_lle::sample_pcm::{ring_pcm, stream_words, stroke_tail};
use nord_lle::tier_chips::TieredChips;
use nord_lle::tiers::EngineTiers;

/// The key and velocity the golden `sy-key` feed uses.
const KEY: u8 = 60;
const VELOCITY: u8 = 100;
const RING: u32 = 0xC0000;
const RING_FRAMES: u32 = 128;
/// Ring write pointer of voice 0.
const WRITE_POINTER: u32 = 0x92426;
/// First start / loop word the ARM sends for voice 0 (page, position pairs).
const WORDS: u32 = 0x9240A;
/// The voice's parameter pointer; the latched factor sits 16 words below, the level 18.
const PARAMS: u32 = 0x9243C;
const PAGE_DATA: u32 = 0x3FE0;
/// SY control passes per ARM tick: `43,402.34375 / 2` passes and 24,000 ticks a second.
const PASSES_PER_TICK: f64 = 43_402.343_75 / 2.0 / 24_000.0;

/// The image directory with `sample` in place of `arm/sample.nsmp4`.
fn copy_dir(base: &Path, sample: &[u8], name: &str) -> PathBuf {
    let out = std::env::temp_dir().join(format!("ns4-sy-loop-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(out.join("arm")).unwrap();
    let copy = |from: &Path, to: &Path| {
        for f in std::fs::read_dir(from).unwrap().flatten() {
            if f.path().is_file() {
                std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
            }
        }
    };
    copy(base, &out);
    copy(&base.join("arm"), &out.join("arm"));
    for chip in ["PNO", "ORG", "SY", "SMP", "FX"] {
        if base.join(chip).is_dir() {
            std::fs::create_dir_all(out.join(chip)).unwrap();
            copy(&base.join(chip), &out.join(chip));
        }
    }
    std::fs::write(out.join("arm/sample.nsmp4"), sample).unwrap();
    out
}

/// `sample` with the decay field `decay` in the stroke of the played note and, with
/// `loop_from`, the loop moved to the first block at or after that frame.
fn patched(sample: &[u8], decay: u16, loop_from: Option<usize>) -> Vec<u8> {
    let words = stream_words(sample, KEY, VELOCITY).expect("stroke of the note");
    let tail: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    let chunk = parse_nsmp_chunks(sample)
        .unwrap()
        .into_iter()
        .find(|c| &c.tag == b"\0stk" && c.payload.ends_with(&tail))
        .expect("stroke chunk");
    let base = chunk.payload.as_ptr() as usize - sample.as_ptr() as usize;
    let header = chunk.payload.len() - tail.len();
    let channels = usize::from(chunk.payload[8]);
    let mut out = sample.to_vec();
    out[base + 0x29..base + 0x2B].copy_from_slice(&decay.to_be_bytes());
    if let Some(from) = loop_from {
        let (mut at, mut frames) = (0usize, 0usize);
        while frames < from {
            let head = words[at] as usize;
            let n = (head & 0x3FFF) / channels;
            frames += n;
            at += 1 + (n * ((head >> 19 & 0xF) + 1)).div_ceil(32) * channels;
        }
        let head = (words[at] | 1 << 18).to_be_bytes();
        out[base + header + 4 * at..base + header + 4 * at + 4].copy_from_slice(&head);
        let w1 = u32::from_be_bytes(chunk.payload[0x12..0x16].try_into().unwrap());
        out[base + 0x24..base + 0x28].copy_from_slice(&(w1 + at as u32).to_be_bytes());
    }
    out
}

/// What one run of the note showed.
struct Run {
    /// Left ring frames in the order they were written.
    ring: Vec<f32>,
    /// The latched factor once it left 1.0.
    factor: Option<f32>,
    /// `(tick, level)` of every store of the voice level after that.
    levels: Vec<f32>,
    ticks_after_latch: u64,
}

/// Plays the note for `ticks` with the SY fed by its own chain, stopping early once the ring holds
/// `frames` frames.
fn run(dir: &Path, sample: &[u8], ticks: u64, frames: usize) -> Run {
    let w = FirmwareWorld::open(dir).expect("world");
    let sc = find("sy-key").unwrap();
    let words = stream_words(sample, KEY, VELOCITY).unwrap();
    let engine = |stream: Option<(u32, u32)>| {
        let mut built = w.build_chain_stream(sc).expect("build");
        if let Some((start, offset)) = stream {
            let mut image = vec![0u32; offset as usize];
            image.extend_from_slice(&words);
            for c in built.chips.chips.iter_mut().filter(|c| c.name == "sy") {
                c.node.set_chain_stream(start, &image);
            }
        }
        let TieredChips { chips, handles } = built.chips;
        let mut e = LleEngine::new(built.arm, chips, built.routes, Precision::Exact).unwrap();
        e.attach_handles(handles).unwrap();
        e.set_tiers(EngineTiers::BASELINE).unwrap();
        let sy = e.node_names().iter().position(|n| n == "sy").unwrap();
        (e, sy)
    };

    // first pass: where the ARM says the stroke starts
    let (mut e, sy) = engine(None);
    let mut events = w.events(sc, ticks).into_iter().peekable();
    let mut start = None;
    for t in 0..ticks {
        while let Some((_, ev)) = events.next_if(|(at, _)| *at <= t) {
            e.handle_event(ev);
        }
        e.step().expect("step before the note");
        let c = e.bus.nodes_mut()[sy].core_mut().unwrap();
        let v: [u32; 10] = std::array::from_fn(|k| c.dm_read(WORDS + k as u32).unwrap());
        if v[0] != 0 {
            let first = start.map_or(v[0] * PAGE_DATA + v[1], |s: (u32, u32)| s.0);
            start = Some((first, v[9]));
            // the loop end is the last of the record words
            if v[5] != 0 {
                break;
            }
        }
    }

    let (mut e, sy) = engine(Some(start.expect("no start words")));
    let mut events = w.events(sc, ticks).into_iter().peekable();
    let mut out = Run {
        ring: Vec::new(),
        factor: None,
        levels: Vec::new(),
        ticks_after_latch: 0,
    };
    let mut written = 0;
    for t in 0..ticks {
        while let Some((_, ev)) = events.next_if(|(at, _)| *at <= t) {
            e.handle_event(ev);
        }
        e.step().expect("step");
        let c = e.bus.nodes_mut()[sy].core_mut().unwrap();
        let pointer = c.dm_read(WRITE_POINTER).unwrap();
        if (RING..RING + 2 * RING_FRAMES).contains(&pointer) {
            let now = (pointer - RING) / 2;
            while written != now {
                out.ring
                    .push(f32::from_bits(c.dm_read(RING + 2 * written).unwrap()));
                written = (written + 1) % RING_FRAMES;
            }
        }
        let params = c.dm_read(PARAMS).unwrap();
        if out.factor.is_none() && (0x80000..0x100000).contains(&params) {
            let factor = f32::from_bits(c.dm_read(params - 16).unwrap());
            if factor > 0.0 && factor < 1.0 {
                out.factor = Some(factor);
                (c.watch, c.watch_len, c.watch_limit) = (params - 18, 1, usize::MAX);
            }
        } else if out.factor.is_some() {
            out.ticks_after_latch += 1;
        }
        if out.ring.len() >= frames {
            break;
        }
    }
    let c = e.bus.nodes_mut()[sy].core_mut().unwrap();
    out.levels = c.watch_hits.iter().map(|h| f32::from_bits(h.2)).collect();
    out
}

fn images() -> Option<(PathBuf, Vec<u8>)> {
    let dir = dir_from_env()?;
    let sample = std::fs::read(dir.join("arm/sample.nsmp4")).ok()?;
    Some((dir, sample))
}

#[test]
fn the_voice_level_decays_by_the_latched_factor_once_per_control_pass() {
    let Some((dir, sample)) = images() else {
        nord_testskip::skip("NS4_LLE_DIR not set or images incomplete");
        return;
    };
    const DECAY: u16 = 1000;
    let sample = patched(&sample, DECAY, Some(2_000));
    let dir = copy_dir(&dir, &sample, "decay");
    let r = run(&dir, &sample, 24_000, usize::MAX);
    std::fs::remove_dir_all(&dir).ok();

    let want = 1.0 - f32::from(DECAY) * (-23f32).exp2();
    let factor = r.factor.expect("the loop start block latches the factor");
    assert_eq!(factor, want);
    assert!(r.levels.len() > 1_000, "{} stores", r.levels.len());
    for (n, w) in r.levels.windows(2).take(4_000).enumerate() {
        let ratio = w[1] / w[0];
        assert!((ratio - want).abs() < 2e-7, "store {n}: {ratio}");
    }
    let passes = r.levels.len() as f64 / r.ticks_after_latch as f64;
    assert!((passes - PASSES_PER_TICK).abs() < 1e-3, "{passes} per tick");
}

#[test]
fn the_ring_runs_over_the_loop_end_without_a_cross_fade() {
    let Some((dir, sample)) = images() else {
        nord_testskip::skip("NS4_LLE_DIR not set or images incomplete");
        return;
    };
    // no decay, the stroke's own loop
    let sample = patched(&sample, 0, None);
    let (c0, c1) = stroke_tail(&sample, KEY, VELOCITY).unwrap();
    let pcm = ring_pcm(&sample, KEY, VELOCITY, c0, c1).unwrap();
    let words = stream_words(&sample, KEY, VELOCITY).unwrap();
    let tail: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    let stroke = parse_nsmp_chunks(&sample)
        .unwrap()
        .into_iter()
        .find(|c| &c.tag == b"\0stk" && c.payload.ends_with(&tail))
        .map(|c| decode_nsmp_stk_payload(c.payload).unwrap())
        .unwrap();
    let (ls, le) = (stroke.loop_start.unwrap(), stroke.loop_end.unwrap());
    let dir = copy_dir(&dir, &sample, "seam");
    // one whole turn of the loop and the start of the next
    let turns = le + (le - ls) + 128;
    let r = run(&dir, &sample, 200_000, turns);
    std::fs::remove_dir_all(&dir).ok();

    assert!(r.ring.len() >= turns, "{} frames", r.ring.len());
    // the 64 frames before the loop end are the recording (no fade out), what follows is the
    // loop again and again (no fade in, every block decoded). The ring's one pole recursion
    // (`ring_pcm`) keeps its state over the jump, so each frame is the recording's input term
    // `pcm[from] - c0 * pcm[from - 1]` on top of the frame played before it.
    let mut played = pcm[2 * (le - 65)];
    for (n, &frame) in r.ring.iter().enumerate().take(turns).skip(le - 64) {
        let from = if n < le { n } else { ls + (n - le) % (le - ls) };
        played = c0 * played + (pcm[2 * from] - c0 * pcm[2 * from - 2]);
        let diff = (frame - played).abs();
        assert!(diff < 1e-8, "frame {n}: {diff:e}");
    }
}

/// The ring holds a stroke at 1/64 of the engine's full scale. EMPIRICAL (this test, one stroke).
const RING_SCALE: f32 = 64.0;

/// The data the engine loops over (the default since D1769) is the data in the SY ring: the stroke
/// after its tail filter, `[loop start, loop end)` again and again. The indexing is redone here and
/// the engine does not run, so this checks the decoded sound and its loop points, not the reader.
#[test]
fn the_loop_the_engine_reads_is_the_one_in_the_sy_ring() {
    let Some((dir, sample)) = images() else {
        nord_testskip::skip("NS4_LLE_DIR not set or images incomplete");
        return;
    };
    let sample = patched(&sample, 0, None);
    let sound = SynthSampleSound::from_nsmp4_bytes(&sample).unwrap();
    let zone = sound
        .zones
        .iter()
        .find(|z| (z.key_low..=z.key_high).contains(&KEY))
        .expect("zone");
    let (ls, le) = (zone.loop_start.unwrap(), zone.loop_end.unwrap());
    let pcm = zone.deemphasis.as_ref().map_or(&zone.pcm, |d| &d.0);
    let dir = copy_dir(&dir, &sample, "native");
    let turns = le + 3 * (le - ls);
    let r = run(&dir, &sample, 400_000, turns);
    std::fs::remove_dir_all(&dir).ok();

    assert!(r.ring.len() >= turns, "{} frames", r.ring.len());
    let mut worst = (0.0f32, 0.0f32);
    for (n, &frame) in r.ring.iter().enumerate().take(turns) {
        let from = if n < le { n } else { ls + (n - le) % (le - ls) };
        let part = if n < le { &mut worst.0 } else { &mut worst.1 };
        *part = part.max((frame * RING_SCALE - pcm[from]).abs());
    }
    eprintln!(
        "native against ring, {} frames, loop {ls}..{le}: worst {:e} before the loop end, {:e} after",
        turns, worst.0, worst.1
    );
    assert!(worst.0 < 1e-6 && worst.1 < 1e-6, "{worst:?}");
}
