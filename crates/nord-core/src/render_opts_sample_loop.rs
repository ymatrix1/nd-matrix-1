//! The sample loop switch of the shared firmware options (`--sample-loop-fw`).
//!
//! The SY's loop (`synth/sample_loop.rs`): the interpolation taps wrap over the loop end and a
//! stroke with a decay field loops and fades. EMPIRICAL against the LLE
//! (`docs/research/synth-sample-loop-words.md`); opt-in until a render sweep flips it.
//! The LLE comparison is not repeated by a committed check.

use crate::engine::Stage4Engine;

/// Applies `--sample-loop-fw` to the three synth layers. Plain field writes, safe between blocks.
pub fn apply_sample_loop(engine: &mut Stage4Engine, on: bool) {
    for s in [
        &mut engine.synth_a,
        &mut engine.synth_b,
        &mut engine.synth_c,
    ] {
        s.sample_loop_fw = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn the_flag_is_off_by_default_and_reaches_every_layer() {
        assert!(!FirmwareOptions::default().sample_loop_fw);
        assert!(!FirmwareOptions::legacy_all().sample_loop_fw);
        let o = FirmwareOptions::from_args(&["--sample-loop-fw".to_string()]).unwrap();
        assert!(o.sample_loop_fw && o.summary().contains("sample-loop-fw"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.sample_loop_fw && e.synth_b.sample_loop_fw && e.synth_c.sample_loop_fw);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.synth_a.sample_loop_fw && !e.synth_c.sample_loop_fw);
    }
}
