//! Writes one program per ANALOG wave with its native renders, in the layout
//! `tools/synth_osc_level_lle.py` renders in the firmware emulation.
//!
//! Usage: `synth_wave_variants OUT --wave C:W[:CTRL] [--wave ...] [--filter lp24:500]
//! [--lfo-osc-ctrl 127] [--octave -1] [--transpose 1] [--render TAG=FLAGS ...]`, for example
//! `--wave 0:2 --wave 5:1 --render def= --render "lle=--synth-p lle"`.
//! See `docs/research/synth-osc-level-lle.md`.

use nord_core::cbin::CbinFile;
use nord_core::render::render_timeline;
use nord_core::render_opts::FirmwareOptions;
use nord_tools::full_census::{dry_program_bytes, frame_of_tick, parse_event, RATE};
use nord_tools::sweep_load::{build_engine_at, flag, PianoCache, SynthCache};
use nord_tools::wav_io::write_wav;
use nord_tools::wave_variants::{parse_filter, program_bytes, Setup, Wave};
use std::collections::HashMap;
use std::path::PathBuf;

/// Note on and off in control ticks and the render length. ASSUMED: tool convention, the note of
/// `tools/lle_full_census.py`.
const EVENTS: [&str; 2] = ["1500:on:60:100", "9500:off:60"];
const TICKS: u64 = 14_000;

/// The signed value of `name`, `0` when absent.
fn number(args: &[String], name: &str) -> Result<i8, String> {
    flag(args, name).map_or(Ok(0), |v| {
        v.parse().map_err(|_| format!("invalid {name} '{v}'"))
    })
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).ok_or("usage: synth_wave_variants OUT [...]")?);
    let many = |name: &str| -> Vec<String> {
        args.windows(2)
            .filter(|w| w[0] == name)
            .map(|w| w[1].clone())
            .collect()
    };
    let waves: Vec<Wave> = many("--wave")
        .iter()
        .map(|w| Wave::parse(w))
        .collect::<Result<_, _>>()?;
    let setup = Setup {
        filter: flag(&args, "--filter")
            .map(|f| parse_filter(f))
            .transpose()?,
        lfo_to_osc_ctrl: flag(&args, "--lfo-osc-ctrl")
            .map(|a| a.parse().map_err(|_| "invalid --lfo-osc-ctrl".to_string()))
            .transpose()?,
        octave: number(&args, "--octave")?,
        transpose: number(&args, "--transpose")?,
    };
    let renders: Vec<(String, Vec<String>)> = many("--render")
        .iter()
        .map(|r| {
            let (tag, flags) = r.split_once('=').ok_or("--render TAG=FLAGS")?;
            Ok((
                tag.to_string(),
                flags.split_whitespace().map(String::from).collect(),
            ))
        })
        .collect::<Result<_, String>>()?;
    let events = EVENTS
        .iter()
        .map(|e| parse_event(&e.replace(":60", &format!(":{}", std::env::var("NOTE").unwrap_or("60".into())))))
        .collect::<Result<Vec<_>, _>>()?;
    std::fs::create_dir_all(out.join("progs")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out.join("native")).map_err(|e| e.to_string())?;
    let mut index = String::new();
    for wave in waves {
        let slug = wave.slug();
        let dry = dry_program_bytes(&program_bytes(wave, &setup)?)?;
        let path = out.join("progs").join(format!("{slug}.dry.ns4p"));
        std::fs::write(&path, &dry).map_err(|e| e.to_string())?;
        let program = CbinFile::parse(&dry)
            .and_then(|f| f.decode_program())
            .map_err(|e| e.to_string())?;
        for (tag, flags) in &renders {
            let mut opts = FirmwareOptions::from_args(flags)?;
            nord_tools::sweep_flags::apply_legacy_flags(&mut opts, flags);
            let (pianos, synths): (PianoCache, SynthCache) = (HashMap::new(), HashMap::new());
            let mut engine = build_engine_at(
                RATE as f32,
                &program,
                &Default::default(),
                &pianos,
                &synths,
                &opts,
            );
            let (l, r) = render_timeline(&mut engine, &events, frame_of_tick(TICKS));
            std::fs::write(
                out.join("native").join(format!("{slug}.{tag}.wav")),
                write_wav(&[l, r], RATE.round() as u32),
            )
            .map_err(|e| e.to_string())?;
        }
        let row = serde_json::json!({
            "slug": slug,
            "program": path.display().to_string(),
            "dry_program": path.display().to_string(),
            "engines": ["synth"],
            "reverb_type": null,
            "sample": null,
            "piano": null,
        });
        index.push_str(&format!("{row}\n"));
    }
    std::fs::write(out.join("index.jsonl"), index).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_options_default_to_zero_and_reject_text() {
        let args: Vec<String> = ["x", "--octave", "-1", "--transpose", "a"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(number(&args, "--octave"), Ok(-1));
        assert_eq!(number(&args, "--absent"), Ok(0));
        assert!(number(&args, "--transpose").is_err());
    }
}
