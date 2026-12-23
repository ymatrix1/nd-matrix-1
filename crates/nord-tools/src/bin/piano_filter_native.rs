//! `piano_filter_native`: the native piano note with and without its firmware Clav filter, as two
//! WAV files, for `tools/smp_iir_compare.py` (`docs/research/smp-iir-accelerator.md`).
//!
//! ```text
//! NS4_WAVE_TABLES=<OS update file> piano_filter_native --npno FILE --rocker 2 --rate 48000 \
//!     --off off.wav --on on.wav [--note 60] [--velocity 100] [--seconds 2]
//! ```
//! `on.wav` is the note through the firmware timbre filter, `off.wav` the same note without the
//! filter (no timbre, or for classes with a per-note gain that gain alone); the filter is linear,
//! so their spectral ratio is its response.

use nord_core::cbin::piano_preset::timbre_of_raw;
use nord_core::piano::timbre_filter::{self, TimbreFilterTable};
use nord_core::piano::timbre_gain::{mode_for_class, raw_of};
use nord_core::piano::{NpnoSound, PianoLayer, PianoTimbre};
use nord_tools::wav_io::write_wav;
use std::sync::Arc;

/// The env var naming the OS update file the table is read from.
const WAVE_TABLES_ENV: &str = "NS4_WAVE_TABLES";

struct Note {
    rate: f32,
    note: u8,
    velocity: u8,
    seconds: f32,
}

/// What a render plays on top of the dry engine.
#[derive(Clone, Copy, PartialEq)]
enum Path {
    /// No timbre.
    Dry,
    /// The firmware per-note gain of the rocker value, without the filter.
    Gain(u8),
    /// The firmware timbre of the rocker value, filter included.
    Filter(u8),
}

/// The reference of `rocker` on a sound of file class `class`: a mode with a note gain keeps the
/// gain, so the ratio of the two files is the filter alone.
fn reference(class: u8, rocker: u8) -> Path {
    match mode_for_class(Some(class), raw_of(timbre_of_raw(rocker))) {
        Some(_) => Path::Gain(rocker),
        None => Path::Dry,
    }
}

/// Renders the note, releasing it at 75 % so the tail decays to silence inside the file.
fn render(
    sound: &Arc<NpnoSound>,
    n: &Note,
    path: Path,
    table: Option<&Arc<TimbreFilterTable>>,
) -> [Vec<f32>; 2] {
    let mut layer = PianoLayer::new(n.rate);
    layer.set_sound(Some(sound.clone()));
    match path {
        Path::Dry => layer.timbre = PianoTimbre::Off,
        Path::Gain(raw) | Path::Filter(raw) => {
            layer.timbre = timbre_of_raw(raw);
            layer.timbre_rocker = Some(raw);
            layer.set_firmware_piano_timbre(true);
            if path == Path::Filter(raw) {
                layer.set_timbre_filter_table(table.cloned());
            }
        }
    }
    let frames = (n.rate * n.seconds) as usize;
    let mut out = [Vec::with_capacity(frames), Vec::with_capacity(frames)];
    layer.note_on(n.note, n.velocity);
    for i in 0..frames {
        if i == frames / 2 {
            layer.note_off(n.note);
        }
        let [l, r] = layer.render_frame();
        out[0].push(l);
        out[1].push(r);
    }
    out
}

fn run(args: &[String]) -> Result<(), String> {
    let value = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let need = |k: &str| value(k).ok_or_else(|| format!("missing {k}"));
    let number =
        |k: &str, d: f32| value(k).map_or(Ok(d), |v| v.parse().map_err(|e| format!("{k}: {e}")));
    let bytes = std::fs::read(need("--npno")?).map_err(|e| e.to_string())?;
    let sound = Arc::new(NpnoSound::from_npno_bytes(&bytes)?);
    let rocker: u8 = need("--rocker")?
        .parse()
        .map_err(|e| format!("--rocker: {e}"))?;
    let n = Note {
        rate: number("--rate", 48_000.0)?,
        note: number("--note", 60.0)? as u8,
        velocity: number("--velocity", 100.0)? as u8,
        seconds: number("--seconds", 4.0)?,
    };
    // without the table the filter would silently not run
    let table = timbre_filter::load(std::env::var(WAVE_TABLES_ENV).ok().as_deref())?
        .ok_or_else(|| format!("{WAVE_TABLES_ENV} must name an OS update file"))?;
    let class = *bytes.get(0x44).ok_or("short .npno")?;
    for (key, path) in [
        ("--off", reference(class, rocker)),
        ("--on", Path::Filter(rocker)),
    ] {
        let [l, r] = render(&sound, &n, path, Some(&table));
        std::fs::write(need(key)?, write_wav(&[l, r], n.rate as u32)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_synthetic_note_renders_the_same_without_a_table() {
        let sound = Arc::new(NpnoSound::new_synthetic("t", 60, &[0.25; 4096], 48_000.0));
        let n = Note {
            rate: 48_000.0,
            note: 60,
            velocity: 100,
            seconds: 0.05,
        };
        let off = render(&sound, &n, Path::Dry, None);
        assert_eq!(off[0].len(), 2400);
        assert!(off[0].iter().any(|v| *v != 0.0));
        // without a table the filter path is the gain path, sample for sample
        assert_eq!(
            render(&sound, &n, Path::Filter(2), None),
            render(&sound, &n, Path::Gain(2), None)
        );
    }

    #[test]
    fn the_reference_keeps_the_gain_only_where_the_class_has_one() {
        assert!(reference(4, 2) == Path::Dry);
        assert!(reference(1, 2) == Path::Gain(2));
        assert!(reference(1, 0) == Path::Dry);
    }

    #[test]
    fn missing_arguments_are_named() {
        assert_eq!(run(&[]), Err("missing --npno".into()));
    }
}
