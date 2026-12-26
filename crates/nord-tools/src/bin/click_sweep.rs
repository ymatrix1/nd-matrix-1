//! Runs the click stress scenarios (`nord_core::click`) on every `.ns4p` program of a backup and
//! prints one JSON line per program.
//!
//! Usage: `cargo run --release -p nord-tools --bin click_sweep -- <backup.ns4b>
//! [--skip N] [--limit N] [--only <substring>] [--legacy-output-limiter]`
//!
//! The "program" scenario changes to the next program of the list and back, with the sounds of the
//! first (the sound swap itself is not exercised). Output holds derived numbers only.

use nord_core::cbin::{CbinFile, Ns4BackupArchive, ProgramDecoded};
use nord_core::click::stress::{run, scenarios};
use nord_core::render_opts::FirmwareOptions;
use nord_tools::sweep_load::{build_engine, flag, load_sounds, PianoCache, SynthCache, FS};
use serde_json::json;
use std::collections::HashMap;
use std::fs::File;

/// The options of the run: the engine defaults, the limiter off on request.
fn options(args: &[String]) -> FirmwareOptions {
    FirmwareOptions {
        output_limiter: !args.iter().any(|a| a == "--legacy-output-limiter"),
        ..FirmwareOptions::default()
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .ok_or("usage: click_sweep <backup.ns4b> [--skip N] [--limit N] [--only S]")?;
    let number = |name: &str| flag(&args, name).and_then(|v| v.parse::<usize>().ok());
    let only = flag(&args, "--only");
    let archive = Ns4BackupArchive::open(path).map_err(|e| e.to_string())?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let names: Vec<String> = archive
        .entries_with_ext(".ns4p")
        .iter()
        .map(|e| e.name.clone())
        .filter(|n| only.is_none_or(|s| n.contains(s.as_str())))
        .collect();
    let decode = |file: &mut File, name: &str| -> Result<ProgramDecoded, String> {
        let bytes = archive.read_entry(file, name).map_err(|e| e.to_string())?;
        CbinFile::parse(&bytes)
            .and_then(|c| c.decode_program())
            .map_err(|e| format!("{name}: {e}"))
    };
    let opts = options(&args);
    let mut pianos: PianoCache = HashMap::new();
    let mut synths: SynthCache = HashMap::new();
    let first = number("--skip").unwrap_or(0).min(names.len());
    let last = names
        .len()
        .min(first.saturating_add(number("--limit").unwrap_or(usize::MAX)));
    for i in first..last {
        let prog = decode(&mut file, &names[i])?;
        let next = decode(&mut file, &names[(i + 1) % names.len()])?;
        let refs = archive.resolve_program_sounds(&prog);
        load_sounds(&archive, &mut file, &refs, &mut pianos, &mut synths);
        let programs = [prog, next];
        let reports: Vec<_> = scenarios(FS, programs.len())
            .iter()
            .map(|s| {
                let mut engine = build_engine(&programs[0], &refs, &pianos, &synths, &opts);
                run(&mut engine, s, &programs)
            })
            .collect();
        println!("{}", json!({ "entry": names[i], "reports": reports }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limiter_is_on_unless_opted_out() {
        assert!(options(&[]).output_limiter);
        assert!(!options(&["--legacy-output-limiter".to_string()]).output_limiter);
    }
}
