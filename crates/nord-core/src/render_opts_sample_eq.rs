//! The switch of the firmware's per-voice sample EQ (`--sample-voice-eq on|off`,
//! `synth/sample_eq/`).
//!
//! On by default when `NS4_WAVE_TABLES` names an OS update file the rows can be read from, like
//! the other file-backed tables (D1314a); `--sample-voice-eq off` and `--legacy-all` keep samples
//! without the band. VERIFIED: the coefficient words equal the running DSP's
//! (`synth::sample_eq` test `the_coefficients_equal_the_words_of_the_running_dsp`).

use crate::engine::Stage4Engine;

/// The value when no flag is given: `Some(true)` with a readable file, else leave the layers alone.
pub(crate) fn default_sample_voice_eq(
    legacy_all: bool,
    env: Option<&str>,
    loadable: impl FnOnce() -> bool,
) -> Option<bool> {
    crate::render_opts_organ_click::default_with_image(legacy_all, env, loadable)
}

/// Applies the switch to the three synth layers; a layer already in the asked state is left alone
/// (the setter reads the environment, and the standalone applies options on the audio thread).
pub fn apply_sample_voice_eq(engine: &mut Stage4Engine, on: Option<bool>) {
    let Some(on) = on else { return };
    for layer in [
        &mut engine.synth_a,
        &mut engine.synth_b,
        &mut engine.synth_c,
    ] {
        if on != layer.sample_voice_eq_loaded() {
            layer.set_sample_voice_eq(on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn the_default_needs_a_readable_file_and_no_legacy_all() {
        assert_eq!(default_sample_voice_eq(false, None, || true), None);
        assert_eq!(default_sample_voice_eq(false, Some("x"), || false), None);
        assert_eq!(default_sample_voice_eq(true, Some("x"), || true), None);
        assert_eq!(
            default_sample_voice_eq(false, Some("x"), || true),
            Some(true)
        );
    }

    #[test]
    fn off_reaches_every_layer_and_shows_in_the_summary() {
        let args = ["--sample-voice-eq".to_string(), "off".to_string()];
        let o = FirmwareOptions::from_args(&args).unwrap();
        assert_eq!(o.sample_voice_eq, Some(false));
        assert!(o.summary().contains("sample-voice-eq=off"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.synth_a.sample_voice_eq_loaded() && !e.synth_c.sample_voice_eq_loaded());
        assert!(FirmwareOptions::from_args(&args[..1]).is_err());
    }
}
