//! A project saved without the edited parameter names restores whole groups. The envelope times
//! of such a project were never heard (a loaded program played its stored knobs, D1875), so a
//! parameter still at its host default must not replace the program's time.

use crate::loader::{LoadJob, Loaded};
use crate::params::Stage4Params;
use crate::program_hold::Group;
use nih_plug::prelude::{FloatParam, FloatRange};
use nord_core::cbin::ProgramDecoded;
use nord_core::engine::Stage4Engine;
use nord_gui::audio::garbage::Bin;
use std::sync::Arc;

/// Times of the program, seconds: none is a host default.
const PROGRAM: [f32; 3] = [2.0, 3.0, 1.5];

/// Loads a program over `p` and restores the armed Synth group of a project without names.
fn restored(p: Arc<Stage4Params>) -> Stage4Engine {
    p.program_hold.bind(&p);
    p.program_hold.moved_handle().restore(None);
    let mut prog = ProgramDecoded::default();
    let l = &mut prog.synth.layer_a;
    l.env_attack_ms = PROGRAM[0] * 1000.0;
    l.env_decay_ms = PROGRAM[1] * 1000.0;
    l.env_release_ms = PROGRAM[2] * 1000.0;
    l.filter_cutoff_hz = 700.0;
    let mut e = Stage4Engine::new(48_000.0);
    Loaded::default().apply(LoadJob::Program(Box::new(prog)), &mut e, &p, &Bin::inline());
    p.program_hold.arm(Group::Synth.bit());
    p.sync_to_engine(&mut e);
    e
}

fn times(e: &Stage4Engine) -> [f32; 3] {
    let s = &e.synth_a;
    [s.attack_sec, s.decay_sec, s.release_sec]
}

#[test]
fn untouched_envelope_parameters_leave_the_programs_times() {
    let p = Arc::new(Stage4Params::default());
    let cutoff = p.synth_filter_cutoff.value();
    let e = restored(p);
    assert_eq!(times(&e), PROGRAM);
    // Cutoff was written by the whole group when such a project was saved, so it still is.
    assert_eq!(e.synth_a.cutoff_hz, cutoff);
}

#[test]
fn an_envelope_parameter_off_its_default_still_wins() {
    let mut p = Arc::new(Stage4Params::default());
    // A restored host value off the default. `set_plain_value` is crate private in nih-plug, so
    // the parameter is replaced in place, and the hold table is told it is off its default.
    Arc::get_mut(&mut p).expect("sole owner").synth_release = FloatParam::new(
        "r",
        4.0,
        FloatRange::Linear {
            min: 0.001,
            max: 10.0,
        },
    );
    p.program_hold.set_test_value("synth_release", 0.9);
    let e = restored(p);
    assert_eq!(times(&e), [PROGRAM[0], PROGRAM[1], 4.0]);
}
