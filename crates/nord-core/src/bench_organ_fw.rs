//! Bench workloads with a firmware organ stage running (TD-15, bean `ns4-4wzo`).
//!
//! The B3 Bass (D71), Farfisa (D74) and B3 processor stages are opt-in and run the firmware
//! routines, so their cost is about a fixed number of operations per DSP call whatever the keys.
//! These engines are the `typical` workload (Scene I, 10 keys held, default FX) with Organ A
//! switched to the model and the stage on: `ns4 bench --scenario organ-bass` / `organ-farfisa` /
//! `organ-b3` / `organ-b3-fast` measure the block cost against the 0.8 ms budget of the PRD, and
//! `organ-bass-off` is the Bass workload without its stage. `--fx-workers auto` adds the worker
//! pool the app and the plugin use by default on Windows and Linux (D1164, D1201).

use crate::engine::Stage4Engine;
use crate::organ::{OrganModel, ScannerMode, ToneWheelSource};

/// The typical engine with Organ A on the Bass (`bass`) or Farfisa stage; `exact` picks the bit
/// identical Bass routines (the hashes of D294 and D296 belong to them), else the fast f64 ones.
pub fn organ_fw_engine(sample_rate: f32, bass: bool, exact: bool) -> Stage4Engine {
    let mut e = Stage4Engine::new(sample_rate);
    let o = &mut e.organ_a;
    if bass {
        o.model = OrganModel::B3;
        o.b3_bass_mode = true;
        o.tonewheel_source = ToneWheelSource::B3Wheels;
        o.set_b3_bass_exact(exact);
        o.set_b3_bass_processor(true);
    } else {
        o.model = OrganModel::Farfisa;
        o.tonewheel_source = ToneWheelSource::FarfisaWheels;
        o.set_farfisa_processor(true);
    }
    press_chord(&mut e);
    e
}

/// The Bass engine of [`organ_fw_engine`] with the firmware stage off, so the difference of the two
/// block times is the stage alone (needs no OS update file).
pub fn organ_bass_off_engine(sample_rate: f32) -> Stage4Engine {
    let mut e = Stage4Engine::new(sample_rate);
    let o = &mut e.organ_a;
    o.model = OrganModel::B3;
    o.b3_bass_mode = true;
    o.tonewheel_source = ToneWheelSource::B3Wheels;
    press_chord(&mut e);
    e
}

/// The typical engine with Organ A on the B3 processor stage (`--b3-processor on`); `fast` picks
/// the f64 routines (`--b3-processor-fast on`).
pub fn organ_b3_fw_engine(sample_rate: f32, fast: bool) -> Stage4Engine {
    let mut e = Stage4Engine::new(sample_rate);
    let o = &mut e.organ_a;
    o.model = OrganModel::B3;
    o.tonewheel_source = ToneWheelSource::B3Wheels;
    o.set_b3_processor_fast(fast);
    o.set_b3_processor(true);
    press_chord(&mut e);
    e
}

/// The B3 of [`organ_b3_vibrato_engine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum B3Path {
    /// The default drawbar sum and the native scanner.
    Default,
    /// The default drawbar sum and the firmware scanner alone (`--b3-scanner-only on`).
    ScanOnly,
    /// `--b3-processor on --b3-scanner on`, bit identical routines.
    Exact,
}

/// The typical engine with Organ A on a B3 with vibrato C3 on `path`.
pub fn organ_b3_vibrato_engine(sample_rate: f32, path: B3Path) -> Stage4Engine {
    let mut e = Stage4Engine::new(sample_rate);
    let o = &mut e.organ_a;
    o.model = OrganModel::B3;
    o.tonewheel_source = ToneWheelSource::B3Wheels;
    o.scanner_mode = ScannerMode::C3;
    match path {
        B3Path::Default => {}
        B3Path::ScanOnly => o.set_b3_scanner_only(true),
        B3Path::Exact => {
            o.set_b3_processor(true);
            o.set_b3_scanner(true);
        }
    }
    press_chord(&mut e);
    e
}

/// The same 10 note chord as `typical_engine`.
fn press_chord(e: &mut Stage4Engine) {
    for note in 55..65 {
        e.handle_midi(crate::midi::MidiEvent::NoteOn {
            channel: 0,
            note,
            velocity: 100,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::{run_engine, typical_engine, BenchConfig, Scenario};
    use crate::fx_pool::FxPool;
    use crate::midi::MidiEvent;
    use std::sync::Arc;

    fn cfg() -> BenchConfig {
        BenchConfig {
            scenario: Scenario::OrganBass,
            warmup_blocks: 20,
            blocks: 40,
            multi_out: true,
            ..BenchConfig::default()
        }
    }

    #[test]
    fn the_stage_runs_and_changes_the_output_of_the_typical_workload() {
        let typical = run_engine(cfg(), typical_engine(48_000.0));
        for bass in [true, false] {
            let status = if bass {
                crate::organ::b3_bass_firmware_status()
            } else {
                crate::organ::farfisa_firmware_status()
            };
            if !matches!(status, Ok(true)) {
                // the stages need the user's OS update file (`NS4_WAVE_TABLES`, D128)
                nord_testskip::skip(format_args!(
                    "no OS update file: skipping the firmware stage workload (bass {bass})"
                ));
                continue;
            }
            let r = run_engine(cfg(), organ_fw_engine(48_000.0, bass, true));
            assert!(r.all_finite && r.peak > 0.0);
            assert_ne!(r.hash, typical.hash, "bass {bass}");
        }
    }

    /// Renders `FRAMES` frames of the Bass engine in blocks of `block`, with a key released and
    /// one pressed at fixed frames.
    fn bass_render(exact: bool, block: usize, workers: usize) -> Vec<u32> {
        const FRAMES: usize = 4096;
        let mut e = organ_fw_engine(48_000.0, true, exact);
        if workers > 0 {
            e.set_fx_pool(FxPool::new(workers, || {}).map(Arc::new));
        }
        let mut out = Vec::new();
        let (mut l, mut r) = (vec![0.0f32; block], vec![0.0f32; block]);
        for start in (0..FRAMES).step_by(block) {
            for (at, on) in [(1024, false), (2048, true)] {
                if start == at {
                    e.handle_midi(if on {
                        MidiEvent::NoteOn {
                            channel: 0,
                            note: 36,
                            velocity: 100,
                        }
                    } else {
                        MidiEvent::NoteOff {
                            channel: 0,
                            note: 55,
                            velocity: 0,
                        }
                    });
                }
            }
            e.process_block(&mut l, &mut r);
            out.extend(l.iter().chain(&r).map(|s| s.to_bits()));
        }
        out
    }

    /// Left then right of every block, put back in frame order.
    fn frames_of(samples: &[u32], block: usize) -> Vec<(u32, u32)> {
        samples
            .chunks(2 * block)
            .flat_map(|c| c[..block].iter().copied().zip(c[block..].iter().copied()))
            .collect()
    }

    #[test]
    fn the_bass_stage_renders_the_same_on_workers_and_at_any_block_size() {
        if !matches!(crate::organ::b3_bass_firmware_status(), Ok(true)) {
            nord_testskip::skip("no OS update file: skipping the Bass worker comparison");
            return;
        }
        let _flush = crate::flush_denormals::FlushDenormals::enable();
        for exact in [true, false] {
            let one = frames_of(&bass_render(exact, 128, 0), 128);
            for (block, workers) in [(32, 0), (512, 0), (32, 3), (128, 3), (512, 3)] {
                let got = frames_of(&bass_render(exact, block, workers), block);
                assert!(
                    got == one,
                    "exact {exact}, block {block}, workers {workers}"
                );
            }
        }
    }

    #[test]
    fn the_stage_off_workload_needs_no_update_file() {
        let e = organ_bass_off_engine(48_000.0);
        assert!(!e.organ_a.b3_bass_processor_on());
        let r = run_engine(cfg(), e);
        assert!(r.all_finite && r.peak > 0.0);
    }

    #[test]
    fn the_b3_processor_workload_runs_its_stage() {
        if !matches!(crate::organ::b3_bass_firmware_status(), Ok(true)) {
            nord_testskip::skip("no OS update file: skipping the B3 processor workload");
            return;
        }
        let e = organ_b3_fw_engine(48_000.0, false);
        assert!(e.organ_a.b3_processor_on() && e.organ_a.b3_firmware_loaded());
        let r = run_engine(cfg(), e);
        assert!(r.all_finite && r.peak > 0.0);
        assert_ne!(r.hash, run_engine(cfg(), typical_engine(48_000.0)).hash);
        // the fast routines round differently, so the stage output is not bit identical
        let fast = run_engine(cfg(), organ_b3_fw_engine(48_000.0, true));
        assert!(fast.all_finite && fast.peak > 0.0 && fast.hash != r.hash);
    }

    #[test]
    fn the_three_vibrato_workloads_differ_with_the_update_file() {
        if !matches!(crate::organ::b3_bass_firmware_status(), Ok(true)) {
            nord_testskip::skip("no OS update file: skipping the B3 vibrato workloads");
            return;
        }
        let hashes = [B3Path::Default, B3Path::ScanOnly, B3Path::Exact].map(|path| {
            let r = run_engine(cfg(), organ_b3_vibrato_engine(48_000.0, path));
            assert!(r.all_finite && r.peak > 0.0, "{path:?}");
            r.hash
        });
        assert!(hashes[0] != hashes[1] && hashes[1] != hashes[2]);
    }

    #[test]
    fn the_leslie_workload_runs_the_firmware_leslie() {
        assert_eq!(Scenario::parse("organ-leslie"), Some(Scenario::OrganLeslie));
        let e = Scenario::OrganLeslie.engine(48_000.0);
        assert!(e.organ_a.leslie_fw.is_some());
        let cfg = BenchConfig {
            scenario: Scenario::OrganLeslie,
            ..cfg()
        };
        let r = run_engine(cfg, e);
        assert!(r.all_finite && r.peak > 0.0);
        assert_ne!(r.hash, run_engine(cfg, typical_engine(48_000.0)).hash);
    }
}
