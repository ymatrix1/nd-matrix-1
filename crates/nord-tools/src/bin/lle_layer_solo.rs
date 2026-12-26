//! One program split into its layers, in the work directory layout of the full-sound census, so
//! `lle_engine_run` (through `tools/lle_layer_parity.py`) and the native core render the same
//! parts: the whole program, the organ, each synth layer and the piano alone.
//!
//! Usage: `cargo run --release -p nord-tools --bin lle_layer_solo -- <backup.ns4b> <entry>
//! <out dir> --ticks N --event TICK:on:NOTE:VEL ... [engine option flags]`
//!
//! The output holds vendor-derived audio and programs: keep it out of the repository (D20, D128).

use nord_core::cbin::{CbinFile, Ns4BackupArchive, ProgramDecoded};
use nord_core::render::render_timeline;
use nord_core::render_opts::FirmwareOptions;
use nord_tools::full_census::{
    dry_program_bytes, engines, frame_of_tick, fx_summary, make_dry, mute_piano,
    oracle_reverb_type, oracle_sounds, parse_event, slug, sounding_mask, synth_summary, RATE,
};
use nord_tools::sweep_load::{build_engine_at, flag, load_sounds, PianoCache, SynthCache};
use nord_tools::wav_io::write_wav;
use serde_json::json;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

/// Bits 4 to 6 of a scene mask are the synth layers A to C (`full_census::sounding_mask`).
const SYNTH_SCENE_BITS: [u8; 3] = [1 << 4, 1 << 5, 1 << 6];
/// Organ bit of `section_enable_i` / `_ii` and the organ bits of a scene mask.
const ORGAN_SECTION: u8 = 0b100;
const ORGAN_SCENE_BITS: u8 = 0b11;
/// Synth bit of `section_enable_i` / `_ii` (organ is `0b100`, piano `0b010`). VERIFIED:
/// `nord_core::engine::routing::default_layer_a`, checked by `a_part_sounds_only_its_layer`.
const SYNTH_SECTION: u8 = 0b001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The program as stored.
    All,
    /// Synth layer 0, 1 or 2 (A, B, C) alone.
    Synth(usize),
    Piano,
    Organ,
}

const PARTS: [(Part, &str); 6] = [
    (Part::All, "all"),
    (Part::Organ, "organ"),
    (Part::Synth(0), "syn_a"),
    (Part::Synth(1), "syn_b"),
    (Part::Synth(2), "syn_c"),
    (Part::Piano, "piano"),
];

fn mute_synth(p: &mut ProgramDecoded, keep: Option<usize>) {
    let layers = [
        &mut p.synth.layer_a,
        &mut p.synth.layer_b,
        &mut p.synth.layer_c,
    ];
    for (i, layer) in layers.into_iter().enumerate() {
        if keep != Some(i) {
            layer.enabled = false;
            p.global.scene_1_mask &= !SYNTH_SCENE_BITS[i];
            p.global.scene_2_mask &= !SYNTH_SCENE_BITS[i];
        }
    }
    if keep.is_none() {
        // an enabled section with no layer bit still plays layer A
        p.global.section_enable_i &= !SYNTH_SECTION;
        p.global.section_enable_ii &= !SYNTH_SECTION;
    }
}

fn mute_organ(p: &mut ProgramDecoded) {
    p.organ.layer_a_enabled = false;
    p.organ.layer_b_enabled = false;
    p.global.scene_1_mask &= !ORGAN_SCENE_BITS;
    p.global.scene_2_mask &= !ORGAN_SCENE_BITS;
    // an enabled section with no layer bit still plays layer A
    p.global.section_enable_i &= !ORGAN_SECTION;
    p.global.section_enable_ii &= !ORGAN_SECTION;
}

/// Whether `part` sounds in a program with this scene mask: a part that does not is skipped, since
/// muting the others could leave an enabled section playing a default layer.
fn sounds(mask: u8, part: Part) -> bool {
    match part {
        Part::All => mask != 0,
        Part::Organ => mask & ORGAN_SCENE_BITS != 0,
        Part::Synth(i) => mask & SYNTH_SCENE_BITS[i] != 0,
        Part::Piano => mask & 0b1100 != 0,
    }
}

/// Leaves only `part` of `p` sounding.
fn solo(p: &mut ProgramDecoded, part: Part) {
    match part {
        Part::All => {}
        Part::Synth(i) => {
            mute_piano(p);
            mute_organ(p);
            mute_synth(p, Some(i));
        }
        Part::Piano => {
            mute_organ(p);
            mute_synth(p, None);
        }
        Part::Organ => {
            mute_piano(p);
            mute_synth(p, None);
        }
    }
}

/// `bytes` of a `.ns4p` with only `part` sounding.
fn part_bytes(bytes: &[u8], part: Part) -> Result<Vec<u8>, String> {
    if part == Part::All {
        return Ok(bytes.to_vec());
    }
    let file = CbinFile::parse(bytes).map_err(|e| e.to_string())?;
    let mut p = file.decode_program().map_err(|e| e.to_string())?;
    solo(&mut p, part);
    Ok(p.to_cbin_file_like(&file)
        .map_err(|e| e.to_string())?
        .to_bytes())
}

fn decode(bytes: &[u8]) -> Result<ProgramDecoded, String> {
    CbinFile::parse(bytes)
        .and_then(|c| c.decode_program())
        .map_err(|e| e.to_string())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes backup entry `name` to `out/sounds` once and returns its path.
fn extract(
    archive: &Ns4BackupArchive,
    file: &mut File,
    out: &Path,
    name: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(e) = name else {
        return Ok(None);
    };
    let ext = Path::new(e).extension().and_then(|x| x.to_str());
    let path = out
        .join("sounds")
        .join(format!("{}.{}", slug(e), ext.unwrap_or("bin")));
    if !path.exists() {
        let data = archive.read_entry(file, e).map_err(|e| e.to_string())?;
        write(&path, &data)?;
    }
    Ok(Some(path.display().to_string()))
}

fn run(args: &[String]) -> Result<usize, String> {
    let usage = "usage: lle_layer_solo <backup.ns4b> <entry> <out> --ticks N --event T:on:N:V...";
    let [backup, entry, out, ..] = args else {
        return Err(usage.into());
    };
    let ticks: u64 = flag(args, "--ticks")
        .and_then(|v| v.parse().ok())
        .ok_or(usage)?;
    let events = args
        .windows(2)
        .filter(|w| w[0] == "--event")
        .map(|w| parse_event(&w[1]))
        .collect::<Result<Vec<_>, _>>()?;
    let options = FirmwareOptions::from_args(args)?;
    let archive = Ns4BackupArchive::open(backup).map_err(|e| e.to_string())?;
    let mut file = File::open(backup).map_err(|e| e.to_string())?;
    let out = PathBuf::from(out);
    for d in ["progs", "native", "sounds"] {
        std::fs::create_dir_all(out.join(d)).map_err(|e| e.to_string())?;
    }
    let bytes = archive
        .read_entry(&mut file, entry)
        .map_err(|e| e.to_string())?;
    let whole = decode(&bytes)?;
    let refs = archive.resolve_program_sounds(&whole);
    let (mut pianos, mut synths): (PianoCache, SynthCache) = (HashMap::new(), HashMap::new());
    load_sounds(&archive, &mut file, &refs, &mut pianos, &mut synths);

    let mut rows = String::new();
    let mut count = 0;
    let mask = sounding_mask(&whole);
    for (part, tag) in PARTS {
        if !sounds(mask, part) {
            continue;
        }
        let name = format!("{}__{tag}", slug(entry));
        let program = out.join("progs").join(format!("{name}.ns4p"));
        let dry_program = out.join("progs").join(format!("{name}.dry.ns4p"));
        let part_data = part_bytes(&bytes, part)?;
        let mut prog = decode(&part_data)?;
        if sounding_mask(&prog) == 0 {
            continue;
        }
        write(&program, &part_data)?;
        write(&dry_program, &dry_program_bytes(&part_data)?)?;
        let layers = engines(&prog);
        let mixed = layers.len() > 1 && layers.contains(&"piano");
        for (variant, dry) in [("wet", false), ("dry", true)] {
            for no_piano in [false, true] {
                if no_piano && !mixed {
                    continue;
                }
                let mut p = decode(&part_data)?;
                if dry {
                    make_dry(&mut p);
                }
                if no_piano {
                    mute_piano(&mut p);
                }
                let mut engine =
                    build_engine_at(RATE as f32, &p, &refs, &pianos, &synths, &options);
                let (l, r) = render_timeline(&mut engine, &events, frame_of_tick(ticks));
                let np = if no_piano { "-np" } else { "" };
                write(
                    &out.join("native").join(format!("{name}.{variant}{np}.wav")),
                    &write_wav(&[l, r], RATE.round() as u32),
                )?;
            }
        }
        let sounds = oracle_sounds(&prog, &refs);
        let mut sound = |e: &Option<String>| extract(&archive, &mut file, &out, e.as_deref());
        let piano = sound(&sounds.piano)?;
        let sample = sound(&sounds.sample)?;
        let mut layer_samples = serde_json::Map::new();
        for (layer, name) in &sounds.layer_samples {
            layer_samples.insert(layer.to_string(), json!(sound(&Some(name.clone()))?));
        }
        let row = json!({
            "entry": entry,
            "slug": name,
            "program": program.display().to_string(),
            "dry_program": dry_program.display().to_string(),
            "engines": layers,
            "synth": synth_summary(&prog, sounding_mask(&prog)),
            "master_compressor": prog.global.master_compressor,
            "fx": fx_summary(&mut prog),
            "reverb_type": oracle_reverb_type(&mut prog),
            "sample": sample,
            "layer_samples": layer_samples,
            "piano": piano,
            "piano_layer": sounds.piano_layer.to_string(),
        });
        rows.push_str(&format!("{row}\n"));
        count += 1;
    }
    write(&out.join("index.jsonl"), rows.as_bytes())?;
    Ok(count)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // the FX chains need a larger stack than some platforms give the main thread
    let count = std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(move || run(&args))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "render thread panicked".to_string())??;
    println!("{count} parts written");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program() -> ProgramDecoded {
        let mut p = ProgramDecoded::default();
        p.organ.layer_a_enabled = false;
        p.organ.layer_b_enabled = false;
        p.piano.layer_a.enabled = true;
        p.synth.layer_a.enabled = true;
        p.synth.layer_b.enabled = true;
        p.synth.layer_c.enabled = true;
        p.global.section_enable_i = 0b011;
        p.global.scene_1_mask = 0b111_0100;
        p
    }

    #[test]
    fn a_part_sounds_only_its_layer() {
        let mut p = program();
        solo(&mut p, Part::Synth(1));
        assert_eq!(sounding_mask(&p), 1 << 5);
        let mut p = program();
        solo(&mut p, Part::Piano);
        assert_eq!(sounding_mask(&p), 1 << 2);
        let mut p = program();
        solo(&mut p, Part::All);
        assert_eq!(sounding_mask(&p), 0b111_0100);
    }

    #[test]
    fn the_organ_is_a_part_and_a_silent_part_is_skipped() {
        let mut p = program();
        p.organ.layer_a_enabled = true;
        p.global.section_enable_i |= ORGAN_SECTION;
        p.global.scene_1_mask |= 0b01;
        let mask = sounding_mask(&p);
        assert!(sounds(mask, Part::Organ) && sounds(mask, Part::Piano));
        solo(&mut p, Part::Organ);
        assert_eq!(sounding_mask(&p), 0b01);
        assert!(!sounds(sounding_mask(&p), Part::Synth(0)));
        assert!(!sounds(sounding_mask(&program()), Part::Organ));
    }

    #[test]
    fn the_whole_program_is_not_rewritten() {
        assert_eq!(part_bytes(b"as is", Part::All).unwrap(), b"as is");
        assert!(part_bytes(b"as is", Part::Piano).is_err());
    }
}
