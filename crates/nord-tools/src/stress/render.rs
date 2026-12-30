//! One scripted render of a program (and the program it changes to) on the native engine, driven
//! the way the app drives it: `handle_midi` at the event's frame, `process_block` between, and a
//! program change as `apply_program` plus a sound swap on the sounding engine (`nord-gui`
//! `audio/callback.rs`).

use super::alloc::counted;
use super::script::{Action, Blocks, CHANGE_S, RELEASE_S, TOTAL_S};
use crate::sweep_load::{build_engine_at, piano_of, synth_of, PianoCache, SynthCache};
use nord_core::cbin::{ProgramDecoded, ProgramSoundRefs};
use nord_core::engine::Stage4Engine;
use nord_core::fx_pool::FxPool;
use nord_core::render_opts::FirmwareOptions;
use std::sync::Arc;
use std::time::Instant;

/// A program with the references of its sounds.
#[derive(Clone, Copy)]
pub struct Program<'a> {
    pub decoded: &'a ProgramDecoded,
    pub refs: &'a ProgramSoundRefs,
}

/// Sounds shared by the two programs of a run.
#[derive(Clone, Copy)]
pub struct Sounds<'a> {
    pub pianos: &'a PianoCache,
    pub synths: &'a SynthCache,
    /// Workers the layer and FX jobs run on, as in the app; `None` renders on one core.
    pub pool: Option<&'a Arc<FxPool>>,
}

/// What one render produced.
#[derive(Debug, Clone, Default)]
pub struct Take {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    /// Frames the master bus would have clamped without its limiter.
    pub clamped_frames: u64,
    /// Allocator calls inside `process_block` and `handle_midi`.
    pub audio_allocs: u64,
    /// Allocator calls of the program change (the app runs it on the audio thread).
    pub change_allocs: u64,
    /// Longest program change in seconds.
    pub change_s: f64,
    /// Longest `process_block` as a share of the duration of its block (blocks of 32 frames up).
    pub worst_load: f64,
    /// 99.9th percentile of the same.
    pub p999_load: f64,
    /// Synth voices still gated at the end, on layers without KB Hold.
    pub stuck_synth: usize,
    /// Piano voices still active at the end.
    pub piano_voices: usize,
}

fn swap_program(e: &mut Stage4Engine, to: Program<'_>, sounds: Sounds<'_>) {
    e.apply_program(to.decoded);
    let piano = |r| piano_of(sounds.pianos, r).map(|(s, _)| Arc::clone(s));
    let synth = |r| synth_of(sounds.synths, r).map(Arc::clone);
    drop(e.piano_a.replace_sound(piano(&to.refs.piano_a)));
    drop(e.piano_b.replace_sound(piano(&to.refs.piano_b)));
    drop(e.synth_a.replace_sample(synth(&to.refs.synth_a)));
    drop(e.synth_b.replace_sample(synth(&to.refs.synth_b)));
    drop(e.synth_c.replace_sample(synth(&to.refs.synth_c)));
}

/// What the app does off the audio thread before the first block (`nord-gui`
/// `standalone_engine`, then the command line options). The preloads install the file backed
/// defaults, so `opts` is applied again or its opt-outs would be lost.
fn prepare(e: &mut Stage4Engine, opts: &FirmwareOptions) {
    e.reserve_audio_stages();
    e.preload_default_organ_tables();
    e.preload_velocity_curves();
    e.piano_a.preload_shaped_release();
    e.piano_b.preload_shaped_release();
    opts.apply_to(e);
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

/// Renders `script` on `from`, changing to `to` at its `ProgramChange`, at `rate` Hz in `blocks`.
pub fn render(
    rate: f32,
    blocks: Blocks,
    script: &[(f64, Action)],
    from: Program<'_>,
    to: Program<'_>,
    sounds: Sounds<'_>,
    opts: &FirmwareOptions,
) -> Take {
    let _flush = nord_core::flush_denormals::FlushDenormals::enable();
    let mut e = build_engine_at(
        rate,
        from.decoded,
        from.refs,
        sounds.pianos,
        sounds.synths,
        opts,
    );
    prepare(&mut e, opts);
    e.set_fx_pool(sounds.pool.cloned());
    let frame_of = |t: f64| (t * f64::from(rate)).round() as usize;
    let total = frame_of(TOTAL_S);
    let mut take = Take {
        left: vec![0.0; total],
        right: vec![0.0; total],
        ..Take::default()
    };
    let bounds = blocks.boundaries(total);
    let mut loads = Vec::with_capacity(bounds.len() + script.len());
    let (mut at, mut next, mut block) = (0usize, 0usize, 0usize);
    while at < total {
        while next < script.len() && frame_of(script[next].0) <= at {
            match script[next].1 {
                Action::Midi(ev) => counted(&mut take.audio_allocs, || e.handle_midi(ev)),
                Action::ProgramChange => {
                    let start = Instant::now();
                    counted(&mut take.change_allocs, || swap_program(&mut e, to, sounds));
                    take.change_s = take.change_s.max(start.elapsed().as_secs_f64());
                }
            }
            next += 1;
        }
        while bounds[block] <= at {
            block += 1;
        }
        let event = script.get(next).map_or(total, |s| frame_of(s.0));
        let end = bounds[block].min(event).min(total);
        let (l, r) = (&mut take.left[at..end], &mut take.right[at..end]);
        let start = Instant::now();
        counted(&mut take.audio_allocs, || e.process_block(l, r));
        if end - at >= 32 {
            loads.push(start.elapsed().as_secs_f64() * f64::from(rate) / (end - at) as f64);
        }
        at = end;
    }
    loads.sort_by(f64::total_cmp);
    take.worst_load = loads.last().copied().unwrap_or(0.0);
    take.p999_load = percentile(&loads, 0.999);
    take.clamped_frames = e.master_bus.clamped_frames;
    take.stuck_synth = [&e.synth_a, &e.synth_b, &e.synth_c]
        .iter()
        .filter(|s| !s.perf.kb_hold)
        .map(|s| s.active_voices().filter(|v| v.2).count())
        .sum();
    take.piano_voices =
        e.piano_a.active_voice_strokes().len() + e.piano_b.active_voice_strokes().len();
    take
}

/// Frames of `rate` Hz at the program change and the release, for the metrics.
pub fn marks(rate: f32) -> (usize, usize) {
    let f = |t: f64| (t * f64::from(rate)).round() as usize;
    (f(CHANGE_S), f(RELEASE_S))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stress::script::script;
    use std::collections::HashMap;

    fn take(blocks: Blocks, rate: f32) -> Take {
        let (p, r) = (ProgramDecoded::default(), ProgramSoundRefs::default());
        let (pianos, synths) = (HashMap::new(), HashMap::new());
        let prog = Program {
            decoded: &p,
            refs: &r,
        };
        let sounds = Sounds {
            pianos: &pianos,
            synths: &synths,
            pool: None,
        };
        render(
            rate,
            blocks,
            &script(1),
            prog,
            prog,
            sounds,
            &FirmwareOptions::default(),
        )
    }

    #[test]
    fn a_default_program_renders_the_whole_script_with_sound_and_no_stuck_gate() {
        let t = take(Blocks::Fixed(512), 22_050.0);
        assert_eq!(t.left.len(), (TOTAL_S * 22_050.0).round() as usize);
        assert!(t.left.iter().chain(&t.right).all(|s| s.is_finite()));
        assert!(t.left.iter().any(|s| s.abs() > 1e-3));
        assert_eq!(t.stuck_synth, 0);
        assert!(t.worst_load >= t.p999_load && t.p999_load > 0.0);
    }

    #[test]
    fn a_worker_pool_renders_the_same_samples() {
        let one = take(Blocks::Fixed(64), 22_050.0);
        let pool = Arc::new(FxPool::new(2, || {}).expect("threads start"));
        let (p, r) = (ProgramDecoded::default(), ProgramSoundRefs::default());
        let (pianos, synths) = (HashMap::new(), HashMap::new());
        let prog = Program {
            decoded: &p,
            refs: &r,
        };
        let sounds = Sounds {
            pianos: &pianos,
            synths: &synths,
            pool: Some(&pool),
        };
        let o = FirmwareOptions::default();
        let many = render(
            22_050.0,
            Blocks::Fixed(64),
            &script(1),
            prog,
            prog,
            sounds,
            &o,
        );
        assert!(one.left == many.left && one.right == many.right);
    }

    #[test]
    fn the_options_win_over_what_the_preloads_install() {
        let mut e = Stage4Engine::new(22_050.0);
        // the preload switches this on with an OS update file
        e.synth_a.stage_unison = true;
        let opts = FirmwareOptions {
            synth_stage_unison: false,
            ..FirmwareOptions::default()
        };
        prepare(&mut e, &opts);
        assert!(!e.synth_a.stage_unison);
    }

    #[test]
    fn marks_and_percentiles() {
        let (change, release) = marks(1_000.0);
        assert_eq!((change, release), (2_400, 4_000));
        assert_eq!(percentile(&[1.0, 2.0, 3.0], 1.0), 3.0);
        assert_eq!(percentile(&[], 0.5), 0.0);
    }
}
