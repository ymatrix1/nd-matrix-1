//! Block render cost and output hash of every `.ns4p` program of a Nord Stage 4 backup: one JSON
//! line per program. The same source builds against older revisions, so two revisions can be
//! compared program by program, and the hash proves that an optimisation changed no bit.
//!
//! Usage: `cargo run --release -p nord-tools --bin program_cost -- <backup.ns4b> [--blocks N]
//! [--block-frames N] [--only S] [--skip N] [--every K] [--limit N]` plus any `FirmwareOptions`
//! flag. With `NS4_WAVE_TABLES` set to an OS update file the programs render with its tables.
//! Single thread (no FX workers), so the number is the whole work of a block. Holds 10 keys with
//! the sustain pedal down, releases them at 3/4 of the run. Numbers only: no audio or vendor data.

use nord_core::cbin::{CbinFile, Ns4BackupArchive};
use nord_core::engine::Stage4Engine;
use nord_core::flush_denormals::FlushDenormals;
use nord_core::midi::MidiEvent;
use nord_core::render_opts::FirmwareOptions;
use nord_tools::sweep_load::{build_engine, flag, load_sounds, PianoCache, SynthCache};
use serde_json::json;
use std::collections::HashMap;
use std::fs::File;
use std::time::Instant;

/// ASSUMED: a tool convention, two hands over the keyboard so that every split zone sounds.
const NOTES: [u8; 10] = [36, 43, 48, 52, 55, 60, 64, 67, 72, 76];

/// FNV-1a over the bit patterns of the samples.
fn fnv(mut h: u64, samples: &[f32]) -> u64 {
    for s in samples {
        for b in s.to_bits().to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// Mean, median, 99th percentile and maximum of the block times in milliseconds.
fn summary(times: &mut [f64]) -> [f64; 4] {
    if times.is_empty() {
        return [0.0; 4];
    }
    times.sort_by(f64::total_cmp);
    let at = |p: usize| times[(times.len() - 1) * p / 100];
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    [mean, at(50), at(99), at(100)]
}

fn note(on: bool, note: u8) -> MidiEvent {
    if on {
        MidiEvent::NoteOn {
            channel: 0,
            note,
            velocity: 100,
        }
    } else {
        MidiEvent::NoteOff {
            channel: 0,
            note,
            velocity: 0,
        }
    }
}

/// Renders `blocks` blocks of `frames` and returns the block times and the output hash.
fn run(engine: &mut Stage4Engine, blocks: usize, frames: usize) -> (Vec<f64>, u64) {
    // The float mode of the real-time audio threads (D441).
    let _flush = FlushDenormals::enable();
    let (mut l, mut r) = (vec![0.0f32; frames], vec![0.0f32; frames]);
    let mut times = Vec::with_capacity(blocks);
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    engine.handle_midi(MidiEvent::ControlChange {
        channel: 0,
        controller: 64,
        value: 127,
    });
    for n in NOTES {
        engine.handle_midi(note(true, n));
    }
    for block in 0..blocks {
        if block == blocks * 3 / 4 {
            for n in NOTES {
                engine.handle_midi(note(false, n));
            }
        }
        let t = Instant::now();
        engine.process_block(&mut l, &mut r);
        times.push(t.elapsed().as_secs_f64() * 1e3);
        hash = fnv(fnv(hash, &l), &r);
    }
    (times, hash)
}

fn main() -> Result<(), String> {
    // The FX chains are big values; a debug build needs more than the default main stack.
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(sweep)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "render thread panicked".to_string())?
}

fn sweep() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).ok_or("usage: program_cost <backup.ns4b>")?;
    let number = |name: &str, d: usize| flag(&args, name).and_then(|v| v.parse().ok()).unwrap_or(d);
    let blocks = number("--blocks", 400);
    let frames = number("--block-frames", 128);
    let only = flag(&args, "--only");
    let options = FirmwareOptions::from_args(&args)?;
    let archive = Ns4BackupArchive::open(path).map_err(|e| e.to_string())?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut pianos: PianoCache = HashMap::new();
    let mut synths: SynthCache = HashMap::new();
    let names: Vec<String> = archive
        .entries_with_ext(".ns4p")
        .iter()
        .map(|e| e.name.clone())
        .filter(|n| only.is_none_or(|s| n.contains(s.as_str())))
        .skip(number("--skip", 0))
        .step_by(number("--every", 1).max(1))
        .take(number("--limit", usize::MAX))
        .collect();
    for name in names {
        let bytes = archive
            .read_entry(&mut file, &name)
            .map_err(|e| e.to_string())?;
        let prog = CbinFile::parse(&bytes)
            .and_then(|c| c.decode_program())
            .map_err(|e| format!("{name}: {e}"))?;
        let refs = archive.resolve_program_sounds(&prog);
        // Decoded sample banks are large: drop them before the process runs out of memory.
        if pianos.len() + synths.len() > 6 {
            pianos.clear();
            synths.clear();
        }
        load_sounds(&archive, &mut file, &refs, &mut pianos, &mut synths);
        let mut engine = build_engine(&prog, &refs, &pianos, &synths, &options);
        engine.reserve_audio_stages();
        let (mut times, hash) = run(&mut engine, blocks, frames);
        let [mean, p50, p99, max] = summary(&mut times);
        println!(
            "{}",
            json!({ "entry": name, "mean": mean, "p50": p50, "p99": p99, "max": max,
                    "hash": format!("{hash:016x}") })
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_reads_mean_median_p99_and_max() {
        let mut t: Vec<f64> = (1..=101).rev().map(f64::from).collect();
        assert_eq!(summary(&mut t), [51.0, 51.0, 100.0, 101.0]);
        assert_eq!(summary(&mut []), [0.0; 4]);
    }

    #[test]
    fn the_hash_sees_the_sign_of_zero() {
        assert_ne!(fnv(1, &[0.0]), fnv(1, &[-0.0]));
    }

    #[test]
    fn a_run_is_deterministic() {
        let go = || {
            let mut e = Stage4Engine::new(48_000.0);
            e.reserve_audio_stages();
            run(&mut e, 8, 64)
        };
        let (a, b) = (go(), go());
        assert_eq!(a.0.len(), 8);
        assert_eq!(a.1, b.1);
    }
}
