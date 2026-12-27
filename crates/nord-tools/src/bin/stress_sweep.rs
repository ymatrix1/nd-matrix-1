//! Stress validation of the native engine over the factory programs (`nord_tools::stress`).
//!
//! Usage: `cargo run --release -p nord-tools --bin stress_sweep -- <backup.ns4b>
//! [--rates 48000,44100,96000] [--blocks 64,32,512,irregular] [--seed N] [--only S] [--every K]
//! [--skip N] [--limit N] [--without bend,wheel,aftertouch,pedal,change] [--dump <dir>] [--workers N] [--engine-flags "..."]`
//!
//! Each program plays the seeded script of `stress::script` and changes to another program half
//! way. The first rate and the first block size are the references the others are compared with;
//! rates after the first render only the first and the last block size.
//! Prints one JSON line per program; `tools/stress_report.py` ranks them. `--skip N --every K`
//! shards a run over K processes. Release build only.

use nord_core::cbin::{CbinFile, Ns4BackupArchive, ProgramDecoded, ProgramSoundRefs};
use nord_core::fx_pool::FxPool;
use nord_core::render::encode_wav_f32_stereo;
use nord_core::render_opts::FirmwareOptions;
use nord_tools::stress::alloc;
use nord_tools::stress::check::{block_diff, health, rate_diff, sustains};
use nord_tools::stress::render::{render, Program, Sounds, Take};
use nord_tools::stress::script::{script, without, Blocks, Rng};
use nord_tools::sweep_load::{flag, load_sounds, panic_message, PianoCache, SynthCache};
use serde_json::{json, Map, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

struct Counting;

// SAFETY: every method forwards unchanged arguments to `System`, which upholds the contract;
// `alloc::note` only touches `const`-initialised thread-local `Cell`s.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        alloc::note();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        alloc::note();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        alloc::note();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        alloc::note();
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Message and location of the last panic.
static PANIC_AT: Mutex<String> = Mutex::new(String::new());

struct Config {
    rates: Vec<f32>,
    blocks: Vec<Blocks>,
    without: Vec<String>,
    /// Directory that receives the reference take of every rate as a WAV (local listening only:
    /// the audio holds factory samples and never goes into the repository).
    dump: Option<String>,
}

fn list<T>(
    args: &[String],
    name: &str,
    default: &str,
    f: impl Fn(&str) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    flag(args, name)
        .map_or(default, String::as_str)
        .split(',')
        .map(|s| f(s.trim()))
        .collect()
}

fn config(args: &[String]) -> Result<Config, String> {
    Ok(Config {
        rates: list(args, "--rates", "48000,44100,96000", |s| {
            s.parse::<f32>().map_err(|e| format!("bad rate '{s}': {e}"))
        })?,
        blocks: list(args, "--blocks", "64,32,512,irregular", Blocks::parse)?,
        without: flag(args, "--without")
            .map(|v| v.split(',').map(|s| s.trim().to_string()).collect())
            .unwrap_or_default(),
        dump: flag(args, "--dump").cloned(),
    })
}

/// The JSON of one program: every rate and block size.
fn run_program(
    cfg: &Config,
    seed: u64,
    from: Program<'_>,
    to: Program<'_>,
    sounds: Sounds<'_>,
    opts: &FirmwareOptions,
) -> Value {
    // validated in `config`
    let events = without(script(seed), &cfg.without).unwrap_or_else(|_| script(seed));
    let mut rates = Map::new();
    let mut base: Option<(f32, Take)> = None;
    for (r, &rate) in cfg.rates.iter().enumerate() {
        // The first rate gets every block size; the others the reference and the last one.
        let last = cfg.blocks.len().saturating_sub(1);
        let plan = cfg.blocks.iter().enumerate();
        let plan = plan.filter(|&(i, _)| r == 0 || i == 0 || i == last);
        let mut reference: Option<Take> = None;
        let mut blocks = Map::new();
        for (_, &b) in plan {
            let take = match catch_unwind(AssertUnwindSafe(|| {
                render(rate, b, &events, from, to, sounds, opts)
            })) {
                Ok(t) => t,
                Err(p) => {
                    let at = PANIC_AT.lock().map(|s| s.clone()).unwrap_or_default();
                    blocks.insert(b.name(), json!({ "panic": panic_message(p), "at": at }));
                    continue;
                }
            };
            let h = health(&take, rate);
            let mut v = json!({
                "health": h, "sustains": sustains(&h),
                "audio_allocs": take.audio_allocs, "change_allocs": take.change_allocs,
                "change_ms": take.change_s * 1e3,
                "worst_load": take.worst_load, "p999_load": take.p999_load,
                "stuck_synth": take.stuck_synth, "piano_voices": take.piano_voices,
            });
            if let Some(r) = &reference {
                v["block_diff"] = json!(block_diff(r, &take));
            }
            blocks.insert(b.name(), v);
            if reference.is_none() {
                reference = Some(take);
            }
        }
        let mut entry = json!({ "blocks": blocks });
        if let Some(r) = reference {
            if let Some(dir) = &cfg.dump {
                let wav = encode_wav_f32_stereo(rate as u32, &r.left, &r.right);
                let path = format!("{dir}/{seed}_{rate}.wav");
                if let Err(e) = std::fs::write(&path, wav) {
                    eprintln!("{path}: {e}");
                }
            }
            match &base {
                Some((base_rate, b)) => {
                    entry["rate_diff"] = json!(rate_diff(b, *base_rate, &r, rate));
                }
                None => base = Some((rate, r)),
            }
        }
        rates.insert(format!("{rate}"), entry);
    }
    Value::Object(rates)
}

struct Loaded {
    entry: String,
    prog: ProgramDecoded,
    refs: ProgramSoundRefs,
}

fn read_program(archive: &Ns4BackupArchive, file: &mut File, name: &str) -> Result<Loaded, String> {
    let bytes = archive.read_entry(file, name).map_err(|e| e.to_string())?;
    let prog = CbinFile::parse(&bytes)
        .and_then(|c| c.decode_program())
        .map_err(|e| format!("{name}: {e}"))?;
    let refs = archive.resolve_program_sounds(&prog);
    Ok(Loaded {
        entry: name.to_string(),
        prog,
        refs,
    })
}

/// Drops the cache entries none of `refs` names.
fn retain_named<T>(cache: &mut HashMap<String, T>, refs: &[&ProgramSoundRefs]) {
    cache.retain(|k, _| {
        refs.iter().any(|r| {
            [&r.piano_a, &r.piano_b, &r.synth_a, &r.synth_b, &r.synth_c]
                .iter()
                .any(|n| n.as_deref() == Some(k.as_str()))
        })
    });
}

/// The program the script of program `i` of `n` changes to: any other one, by the seed.
fn change_target(i: usize, n: usize, seed: u64) -> usize {
    if n < 2 {
        return 0;
    }
    (i + Rng::new(seed ^ 0xC0FF_EE00).range(1, n as u64 - 1) as usize) % n
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .ok_or("usage: stress_sweep <backup.ns4b> [options]")?;
    let cfg = config(&args)?;
    without(Vec::new(), &cfg.without)?;
    let num = |name: &str, d: usize| flag(&args, name).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (every, skip, limit) = (
        num("--every", 1).max(1),
        num("--skip", 0),
        num("--limit", usize::MAX),
    );
    let base_seed = num("--seed", 1) as u64;
    let only = flag(&args, "--only");
    let flags: Vec<String> = flag(&args, "--engine-flags")
        .map(|v| v.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    let opts = FirmwareOptions::from_args(&flags)?;
    let archive = Ns4BackupArchive::open(path).map_err(|e| e.to_string())?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let all: Vec<String> = archive
        .entries_with_ext(".ns4p")
        .iter()
        .map(|e| e.name.clone())
        .collect();
    let picked: Vec<usize> = (0..all.len())
        .filter(|&i| only.is_none_or(|s| all[i].contains(s.as_str())))
        .skip(skip)
        .step_by(every)
        .take(limit)
        .collect();
    std::panic::set_hook(Box::new(|info| {
        if let Ok(mut s) = PANIC_AT.lock() {
            *s = info.to_string();
        }
    }));
    let pool = match num("--workers", 0) {
        0 => None,
        n => Some(Arc::new(
            FxPool::new(n, || {}).ok_or("the workers did not start")?,
        )),
    };
    let (mut pianos, mut synths): (PianoCache, SynthCache) = (HashMap::new(), HashMap::new());
    for i in picked {
        let seed = base_seed.wrapping_mul(10_000) + i as u64;
        let a = read_program(&archive, &mut file, &all[i])?;
        let b = read_program(&archive, &mut file, &all[change_target(i, all.len(), seed)])?;
        // Keep only the sounds this pair names: decoded pianos are hundreds of MB each.
        retain_named(&mut pianos, &[&a.refs, &b.refs]);
        retain_named(&mut synths, &[&a.refs, &b.refs]);
        load_sounds(&archive, &mut file, &a.refs, &mut pianos, &mut synths);
        load_sounds(&archive, &mut file, &b.refs, &mut pianos, &mut synths);
        let from = Program {
            decoded: &a.prog,
            refs: &a.refs,
        };
        let to = Program {
            decoded: &b.prog,
            refs: &b.refs,
        };
        let sounds = Sounds {
            pianos: &pianos,
            synths: &synths,
            pool: pool.as_ref(),
        };
        let line = json!({
            "entry": a.entry, "name": a.prog.name, "change_to": b.entry, "seed": seed,
            "rates": run_program(&cfg, seed, from, to, sounds, &opts),
        });
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn config_has_defaults_and_rejects_bad_values() {
        let c = config(&args(&["x"])).unwrap();
        assert_eq!(c.rates, [48_000.0, 44_100.0, 96_000.0]);
        assert_eq!(c.blocks.len(), 4);
        assert!(config(&args(&["--rates", "a"])).is_err());
        assert!(config(&args(&["--blocks", "0"])).is_err());
    }

    #[test]
    fn the_change_target_is_another_program() {
        for i in 0..20 {
            assert_ne!(change_target(i, 20, i as u64), i);
        }
        assert_eq!(change_target(0, 1, 3), 0);
    }

    #[test]
    fn only_named_sounds_stay_cached() {
        let refs = ProgramSoundRefs {
            synth_b: Some("keep".into()),
            ..ProgramSoundRefs::default()
        };
        let mut cache = HashMap::from([("keep".to_string(), 1), ("drop".to_string(), 2)]);
        retain_named(&mut cache, &[&refs]);
        assert_eq!(cache.keys().collect::<Vec<_>>(), ["keep"]);
    }

    #[test]
    fn a_program_line_compares_blocks_and_rates() {
        let (p, r) = (ProgramDecoded::default(), ProgramSoundRefs::default());
        let (pianos, synths) = (HashMap::new(), HashMap::new());
        let prog = Program {
            decoded: &p,
            refs: &r,
        };
        let cfg = config(&args(&[
            "--rates",
            "16000,22050",
            "--blocks",
            "64,irregular",
        ]))
        .unwrap();
        let v = run_program(
            &cfg,
            1,
            prog,
            prog,
            Sounds {
                pianos: &pianos,
                synths: &synths,
                pool: None,
            },
            &FirmwareOptions::default(),
        );
        assert!(v["16000"]["blocks"]["64"]["health"]["non_finite"] == 0);
        assert!(v["16000"]["blocks"]["irregular"]
            .get("block_diff")
            .is_some());
        assert!(v["16000"].get("rate_diff").is_none() && v["22050"].get("rate_diff").is_some());
    }
}
