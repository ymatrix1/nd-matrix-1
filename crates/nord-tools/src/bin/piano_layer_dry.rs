//! One piano layer of a program rendered dry: the voices before the layer level and the FX, which
//! is what the SMP layer bus carries. The native side of `tools/piano_layer_bus.py`.
//!
//! Usage: `cargo run --release -p nord-tools --bin piano_layer_dry -- <backup.ns4b>
//! <program.ns4p> <a|b> <out.f32> [--note N] [--velocity V] [--frames F] [--rate HZ]`.
//! The output is stereo `L R` f32 little endian at `--rate` (default: the SMP interrupt rate).
//! The engine's own option flags (`--piano-slew-fw`, ...) apply too; without any, the default.

use std::collections::HashMap;
use std::fs::File;

use nord_core::cbin::{CbinFile, Ns4BackupArchive};
use nord_core::engine::Stage4Engine;
use nord_core::midi::MidiEvent;
use nord_core::render_opts::FirmwareOptions;
use nord_tools::sweep_load::{
    build_engine_at, flag, load_sounds, piano_of, PianoCache, SynthCache,
};

/// SMP audio interrupt rate, Hz. VERIFIED: D211, `docs/research/smp-interrupt-rate.md`; checked by
/// `tests::the_smp_rate_is_the_firmware_frame_rate` and `tools/tests/test_audio_clock_firmware.py`.
const SMP_RATE: f32 = 43_402.34;

/// `frames` of one layer's voice output for a note held from frame 0, as `L R` f32 bytes.
fn render_layer(
    engine: &mut Stage4Engine,
    layer_b: bool,
    note: u8,
    velocity: u8,
    frames: usize,
) -> Vec<u8> {
    engine.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note,
        velocity,
    });
    let mut out = Vec::with_capacity(8 * frames);
    for _ in 0..frames {
        let piano = if layer_b {
            &mut engine.piano_b
        } else {
            &mut engine.piano_a
        };
        for sample in piano.render_frame() {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    out
}

/// Errors when the layer's sound is not loaded: the engine would render its built-in tone instead.
fn require_sound(pianos: &PianoCache, r: &Option<String>) -> Result<(), String> {
    piano_of(pianos, r)
        .map(|_| ())
        .ok_or_else(|| format!("piano sound of the layer not loaded from the backup: {r:?}"))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [backup, program, layer, out, ..] = args.as_slice() else {
        return Err(
            "usage: piano_layer_dry <backup.ns4b> <program.ns4p> <a|b> <out.f32> \
                    [--note N] [--velocity V] [--frames F] [--rate HZ]"
                .into(),
        );
    };
    let layer_b = match layer.as_str() {
        "a" => false,
        "b" => true,
        other => return Err(format!("layer must be a or b, got {other}")),
    };
    let number = |name: &str, default: f32| -> Result<f32, String> {
        flag(&args, name).map_or(Ok(default), |v| {
            v.parse().map_err(|_| format!("bad {name}: {v}"))
        })
    };
    let note = number("--note", 60.0)? as u8;
    let velocity = number("--velocity", 100.0)? as u8;
    let frames = number("--frames", 13_000.0)? as usize;
    let rate = number("--rate", SMP_RATE)?;

    let archive = Ns4BackupArchive::open(backup).map_err(|e| e.to_string())?;
    let mut file = File::open(backup).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(program).map_err(|e| format!("{program}: {e}"))?;
    let prog = CbinFile::parse(&bytes)
        .and_then(|c| c.decode_program())
        .map_err(|e| format!("{program}: {e}"))?;
    let refs = archive.resolve_program_sounds(&prog);
    let mut pianos: PianoCache = HashMap::new();
    let mut synths: SynthCache = HashMap::new();
    load_sounds(&archive, &mut file, &refs, &mut pianos, &mut synths);
    require_sound(
        &pianos,
        if layer_b {
            &refs.piano_b
        } else {
            &refs.piano_a
        },
    )?;
    let opts = FirmwareOptions::from_args(&args)?;
    let mut engine = build_engine_at(rate, &prog, &refs, &pianos, &synths, &opts);
    let audio = render_layer(&mut engine, layer_b, note, velocity, frames);
    std::fs::write(out, audio).map_err(|e| format!("{out}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_layer_writes_eight_bytes_a_frame() {
        let mut engine = Stage4Engine::new(SMP_RATE);
        let out = render_layer(&mut engine, false, 60, 100, 16);
        assert_eq!(out.len(), 16 * 8);
        assert!(out.iter().any(|&b| b != 0), "the built-in tone sounds");
    }

    #[test]
    fn own_arguments_leave_the_engine_options_at_their_defaults() {
        let args = |v: &[&str]| v.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let parse = |v: &[&str]| FirmwareOptions::from_args(&args(v)).unwrap();
        let own = parse(&["x.ns4b", "p.ns4p", "a", "out.f32", "--note", "60"]);
        assert!(!own.piano_slew);
        assert!(parse(&["--piano-slew-fw"]).piano_slew);
    }

    #[test]
    fn a_missing_sound_is_an_error_not_the_built_in_tone() {
        let pianos = PianoCache::new();
        assert!(require_sound(&pianos, &None).is_err());
        assert!(require_sound(&pianos, &Some("Piano/x.npno".into())).is_err());
    }

    #[test]
    fn the_smp_rate_is_the_firmware_frame_rate() {
        // the literal is the rate rounded to two decimals
        assert!((f64::from(SMP_RATE) - nord_sharc::audio_clock::FRAME_RATE_HZ).abs() < 0.01);
    }
}
