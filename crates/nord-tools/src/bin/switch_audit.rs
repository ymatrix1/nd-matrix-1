//! Renders every stored switch of the factory programs against its neutral value
//! (`nord_tools::switch_audit`) and prints one JSON line per program and option.
//!
//! Usage: `cargo run --release -p nord-tools --bin switch_audit -- <backup.ns4b>
//! [--per-option N] [--only S] [--skip N] [--every K] [--names FILE] [--options a,b]
//! [--engine-flags "..."]`
//!
//! `--per-option` stops measuring an option after N programs used it (default 12), spread over
//! the backup by visiting every 29th program. `--summary file.jsonl...` prints the table.
//! Output holds derived numbers only. Release build only.

use nord_core::cbin::{CbinFile, Ns4BackupArchive, ProgramDecoded, ProgramSoundRefs};
use nord_core::render::render_timeline;
use nord_core::render_opts::FirmwareOptions;
use nord_tools::sweep_load::{build_engine, flag, load_sounds, PianoCache, SynthCache};
use nord_tools::switch_audit::{apply, cases, difference_db, script, summary, FRAMES};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;

/// Step of the program order, coprime with the 384 programs so a capped option samples all banks.
const STRIDE: usize = 29;

fn render(
    program: &Value,
    refs: &ProgramSoundRefs,
    sounds: (&PianoCache, &SynthCache),
    opts: &FirmwareOptions,
    morph: bool,
) -> Result<(Vec<f32>, Vec<f32>), String> {
    let prog = ProgramDecoded::from_json(&program.to_string()).map_err(|e| e.to_string())?;
    let mut engine = build_engine(&prog, refs, sounds.0, sounds.1, opts);
    Ok(render_timeline(&mut engine, &script(morph), FRAMES))
}

fn print_summary(paths: &[String]) -> Result<(), String> {
    let mut results = Vec::new();
    for path in paths {
        for line in std::fs::read_to_string(path)
            .map_err(|e| format!("{path}: {e}"))?
            .lines()
        {
            let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
            let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
            if let Some(db) = v["db"].as_f64() {
                results.push((text("option"), text("program"), db));
            }
        }
    }
    println!("| Option | Programs | Under -60 dB | Under -40 dB | Median dB | Max dB |");
    println!("|---|---:|---:|---:|---:|---:|");
    for r in summary(&results) {
        println!(
            "| {} | {} | {} | {} | {:.0} | {:.0} |",
            r.name, r.programs, r.silent, r.near, r.median_db, r.max_db
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .ok_or("usage: switch_audit <backup.ns4b> [options] | --summary <jsonl>...")?;
    if path == "--summary" {
        return print_summary(&args[2..]);
    }
    let num = |name: &str, d: usize| flag(&args, name).and_then(|v| v.parse().ok()).unwrap_or(d);
    let cap = num("--per-option", 12);
    let flags: Vec<String> = flag(&args, "--engine-flags")
        .map(|v| v.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    let opts = FirmwareOptions::from_args(&flags)?;
    let wanted: Option<Vec<&str>> = flag(&args, "--options").map(|v| v.split(',').collect());
    let archive = Ns4BackupArchive::open(path).map_err(|e| e.to_string())?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let all: Vec<String> = archive
        .entries_with_ext(".ns4p")
        .iter()
        .map(|e| e.name.clone())
        .collect();
    let only = flag(&args, "--only");
    let order = (0..all.len())
        .map(|i| (i * STRIDE) % all.len())
        .filter(|&i| only.is_none_or(|s| all[i].contains(s.as_str())))
        .skip(num("--skip", 0))
        .step_by(num("--every", 1).max(1));
    let mut used: HashMap<String, usize> = HashMap::new();
    for i in order {
        let name = &all[i];
        let bytes = archive
            .read_entry(&mut file, name)
            .map_err(|e| e.to_string())?;
        let decoded = CbinFile::parse(&bytes)
            .and_then(|c| c.decode_program())
            .map_err(|e| format!("{name}: {e}"))?;
        let program: Value = serde_json::from_str(&decoded.to_json().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let todo: Vec<_> = cases(&program)
            .into_iter()
            .filter(|c| wanted.as_ref().is_none_or(|w| w.contains(&c.name.as_str())))
            .filter(|c| used.get(&c.name).copied().unwrap_or(0) < cap)
            .collect();
        if todo.is_empty() {
            continue;
        }
        let refs = archive.resolve_program_sounds(&decoded);
        // one program at a time: decoded pianos are hundreds of MB each
        let (mut pianos, mut synths): (PianoCache, SynthCache) = (HashMap::new(), HashMap::new());
        load_sounds(&archive, &mut file, &refs, &mut pianos, &mut synths);
        let sounds = (&pianos, &synths);
        let mut base: [Option<(Vec<f32>, Vec<f32>)>; 2] = [None, None];
        let mut counted: Vec<String> = Vec::new();
        for case in todo {
            let slot = usize::from(case.morph);
            if base[slot].is_none() {
                base[slot] = Some(render(&program, &refs, sounds, &opts, case.morph)?);
            }
            let with = base[slot].as_ref().ok_or("no base take")?;
            let without = render(&apply(&program, &case), &refs, sounds, &opts, case.morph)?;
            let db = difference_db((&with.0, &with.1), (&without.0, &without.1));
            println!(
                "{}",
                json!({ "program": name, "option": case.name, "block": case.block, "db": db })
            );
            if db.is_some() && !counted.contains(&case.name) {
                counted.push(case.name);
            }
        }
        for n in counted {
            *used.entry(n).or_default() += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stride_visits_every_program_once() {
        let mut seen = [false; 384];
        for i in 0..384 {
            seen[(i * STRIDE) % 384] = true;
        }
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn a_program_renders_from_its_json_the_same_way_twice() {
        let p: Value = serde_json::from_str(&ProgramDecoded::default().to_json().unwrap()).unwrap();
        let (pianos, synths) = (HashMap::new(), HashMap::new());
        let take = || {
            render(
                &p,
                &ProgramSoundRefs::default(),
                (&pianos, &synths),
                &FirmwareOptions::default(),
                false,
            )
            .unwrap()
        };
        assert_eq!(take(), take());
    }

    #[test]
    fn a_missing_summary_file_is_an_error() {
        assert!(print_summary(&["/no/such.jsonl".into()]).is_err());
    }
}
