//! The sample loop switch of the shared firmware options (`--legacy-sample-loop`).
//!
//! The SY's loop (`synth/sample_loop.rs`): the interpolation taps wrap over the loop end and a
//! stroke with a decay field loops and fades. EMPIRICAL against the LLE
//! (`docs/research/synth-sample-loop-words.md`); on by default since D1769.
//! The LLE comparison is not repeated by a committed check.

use crate::engine::Stage4Engine;

/// Applies the sample loop switch to the three synth layers. Plain field writes, safe between blocks.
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
    fn the_loop_is_on_by_default_and_the_opt_out_reaches_every_layer() {
        assert!(FirmwareOptions::default().sample_loop_fw);
        assert!(!FirmwareOptions::legacy_all().sample_loop_fw);
        let o = FirmwareOptions::from_args(&["--legacy-sample-loop".to_string()]).unwrap();
        assert!(!o.sample_loop_fw && o.summary().contains("legacy-sample-loop"));
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.synth_a.sample_loop_fw, "the engine default");
        o.apply_to(&mut e);
        assert!(!e.synth_a.sample_loop_fw && !e.synth_b.sample_loop_fw);
        assert!(!e.synth_c.sample_loop_fw);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.synth_a.sample_loop_fw && e.synth_c.sample_loop_fw);
        let kept = ["--sample-loop-fw".to_string()];
        assert!(FirmwareOptions::from_args(&kept).unwrap().sample_loop_fw);
        // the opt-out wins over the older opt-in spelling
        let both = ["--sample-loop-fw", "--legacy-sample-loop"].map(String::from);
        assert!(!FirmwareOptions::from_args(&both).unwrap().sample_loop_fw);
    }
}
