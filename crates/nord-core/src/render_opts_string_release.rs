//! The String sample release switch of the shared firmware options
//! (`--sample-string-release`).
//!
//! The special release of OS v1.30 (`synth/string_release.rs`). It changes the release of the
//! factory String samples that carry the block, so it is opt-in
//! ([D1838](../../../docs/decisions/D1838-string-release-is-opt-in.md)).

use crate::engine::Stage4Engine;

/// Applies `--sample-string-release` to the three synth layers. Plain field writes, safe between
/// blocks.
pub fn apply_string_release(engine: &mut Stage4Engine, on: bool) {
    for s in [
        &mut engine.synth_a,
        &mut engine.synth_b,
        &mut engine.synth_c,
    ] {
        s.sample_string_release = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn the_flag_is_off_by_default_and_reaches_every_layer() {
        assert!(!FirmwareOptions::default().sample_string_release);
        assert!(!FirmwareOptions::legacy_all().sample_string_release);
        let o = FirmwareOptions::from_args(&["--sample-string-release".to_string()]).unwrap();
        assert!(o.sample_string_release && o.summary().contains("sample-string-release"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.synth_a.sample_string_release && e.synth_c.sample_string_release);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.synth_a.sample_string_release && !e.synth_b.sample_string_release);
    }
}
