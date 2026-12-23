//! `to_rotary_census <backup.ns4b> [--out FILE]`: programs of a backup whose Piano / Synth layers
//! feed the `TO ROTARY` bus (`docs/research/leslie-bus.md`). Numbers only (D20, D128).

use nord_core::cbin::{CbinFile, Ns4BackupArchive};
use nord_core::engine::Stage4Engine;
use nord_tools::fx_defaults_census::{parse_cli, Cli};
use nord_tools::to_rotary_census::Census;
use std::fs::File;

/// The arguments are those of `fx_defaults_census`; its messages name that binary.
fn cli(args: &[String]) -> Result<Cli, String> {
    parse_cli(args).map_err(|e| e.replace("fx_defaults_census", "to_rotary_census"))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = cli(&args)?;
    let archive = Ns4BackupArchive::open(&cli.backup).map_err(|e| e.to_string())?;
    let mut file = File::open(&cli.backup).map_err(|e| e.to_string())?;
    let mut census = Census::default();
    for e in archive.entries_with_ext(".ns4p") {
        let bytes = archive
            .read_entry(&mut file, &e.name)
            .map_err(|x| x.to_string())?;
        let prog = CbinFile::parse(&bytes)
            .and_then(|c| c.decode_program())
            .map_err(|x| format!("{}: {x}", e.name))?;
        census.add(&mut Stage4Engine::new(48_000.0), &prog);
    }
    match cli.out {
        Some(f) => std::fs::write(f, census.to_csv()).map_err(|e| e.to_string())?,
        None => print!("{}", census.to_csv()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usage_message_names_this_binary() {
        let e = cli(&[]).err().unwrap();
        assert!(e.contains("to_rotary_census <backup.ns4b>"), "{e}");
    }
}
