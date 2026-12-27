//! `sy_frame_compare`: plays one note of a sample program through the firmware images and compares
//! the SY chip's frame words with the native engine's decoder, tail filter, kernels and step (bean
//! `ns4-lla7`, `docs/research/sy-frames-native.md`).
//!
//! ```text
//! sy_frame_compare --dir DIR [--sample FILE.nsmp4] [--note N] [--velocity V] [--ticks N]
//!                  [--synthetic] [--golden N]
//!   DIR          image directory of the golden harness with `arm/eeprom-sample.bin` (a sample
//!                program) and, without `--sample`, `arm/sample.nsmp4`
//!   --synthetic  writes the synthetic blocks of `nord_lle::sy_frames` over the played stroke
//!   --golden N   prints the words of the first N interrupts (only with `--synthetic`: the output
//!                of real audio is not to be committed)
//! ```

use nord_lle::golden::fw::FirmwareWorld;
use nord_lle::sy_frames::{run, splice_stroke, Note, Outcome};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, PartialEq)]
struct Args {
    dir: PathBuf,
    sample: Option<PathBuf>,
    key: u8,
    velocity: u8,
    ticks: u64,
    synthetic: bool,
    golden: usize,
}

fn parse(mut argv: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = Args {
        dir: PathBuf::new(),
        sample: None,
        key: 60,
        velocity: 100,
        ticks: 9000,
        synthetic: false,
        golden: 0,
    };
    while let Some(flag) = argv.next() {
        if flag == "--synthetic" {
            a.synthetic = true;
            continue;
        }
        let value = argv
            .next()
            .ok_or_else(|| format!("{flag}: needs a value"))?;
        let number = || value.parse::<u64>().map_err(|e| format!("{flag}: {e}"));
        let byte = || value.parse::<u8>().map_err(|e| format!("{flag}: {e}"));
        match flag.as_str() {
            "--dir" => a.dir = value.clone().into(),
            "--sample" => a.sample = Some(value.clone().into()),
            "--note" => a.key = byte()?,
            "--velocity" => a.velocity = byte()?,
            "--ticks" => a.ticks = number()?,
            "--golden" => a.golden = number()? as usize,
            _ => return Err(format!("unknown argument {flag}")),
        }
    }
    if a.dir.as_os_str().is_empty() {
        return Err("--dir is required".into());
    }
    if a.golden > 0 && !a.synthetic {
        return Err("--golden needs --synthetic".into());
    }
    Ok(a)
}

fn play(a: &Args) -> Result<Outcome, String> {
    let path = a
        .sample
        .clone()
        .unwrap_or_else(|| a.dir.join("arm/sample.nsmp4"));
    let mut file = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let reference = match a.synthetic {
        true => Some(splice_stroke(&mut file, a.key, a.velocity)?),
        false => None,
    };
    let mut world = FirmwareWorld::open(&a.dir)?;
    let note = Note {
        key: a.key,
        velocity: a.velocity,
        ticks: a.ticks,
        // 256 interrupts read about 410 of the stroke's frames
        interrupts: if a.synthetic { 256 } else { usize::MAX },
    };
    run(&mut world, &file, reference.as_deref(), note)
}

fn main() -> ExitCode {
    let outcome = parse(std::env::args().skip(1)).and_then(|a| play(&a).map(|o| (a, o)));
    match outcome {
        Ok((a, o)) => {
            println!("{:#?}", o.report);
            for i in o.interrupts.iter().take(a.golden) {
                let w = i.words.map(f32::to_bits);
                println!(
                    "    [{:#010x}, {:#010x}, {:#010x}, {:#010x}],",
                    w[0], w[1], w[2], w[3]
                );
            }
            if let Some(i) = o.interrupts.first() {
                println!("step {:#x} gain {:?}", i.step, i.gain.map(f32::to_bits));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Result<Args, String> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn the_directory_is_required_and_golden_needs_the_synthetic_stroke() {
        assert!(args("--note 60").is_err());
        assert!(args("--dir d --golden 4").is_err());
        assert!(args("--dir d --note 300").is_err());
        assert!(args("--dir d --what 1").is_err());
        let a = args("--dir d --synthetic --golden 4 --note 62 --velocity 80 --ticks 99").unwrap();
        assert_eq!((a.key, a.velocity, a.ticks, a.golden), (62, 80, 99, 4));
        assert!(a.synthetic && a.sample.is_none());
    }
}
