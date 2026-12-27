//! The switch of the firmware's velocity low-pass of samples (`--sample-vel-filter on|off`,
//! `synth/sample_vel/`).
//!
//! On by default when `NS4_WAVE_TABLES` names an OS update file the table can be read from, like
//! the sample EQ (D1843); `--sample-vel-filter off` and `--legacy-all` keep samples as before.
//! VERIFIED: the coefficient words equal the running DSP's (`synth::sample_vel::tables` test
//! `the_os_file_gives_the_words_of_the_running_dsp`, needs the OS update file).

use crate::engine::Stage4Engine;

/// The value when no flag is given: `Some(true)` with a readable file, else leave the layers alone.
pub(crate) fn default_sample_vel_filter(
    legacy_all: bool,
    env: Option<&str>,
    loadable: impl FnOnce() -> bool,
) -> Option<bool> {
    crate::render_opts_organ_click::default_with_image(legacy_all, env, loadable)
}

/// Applies the switch to the three synth layers; a layer already in the asked state is left alone
/// (the setter reads the environment, and the standalone applies options on the audio thread).
pub fn apply_sample_vel_filter(engine: &mut Stage4Engine, on: Option<bool>) {
    let Some(on) = on else { return };
    for layer in [
        &mut engine.synth_a,
        &mut engine.synth_b,
        &mut engine.synth_c,
    ] {
        if on != layer.sample_vel_filter_loaded() {
            layer.set_sample_vel_filter(on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn the_default_needs_a_readable_file_and_no_legacy_all() {
        assert_eq!(default_sample_vel_filter(false, None, || true), None);
        assert_eq!(default_sample_vel_filter(false, Some("x"), || false), None);
        assert_eq!(default_sample_vel_filter(true, Some("x"), || true), None);
        assert_eq!(
            default_sample_vel_filter(false, Some("x"), || true),
            Some(true)
        );
    }

    #[test]
    fn off_reaches_every_layer_and_shows_in_the_summary() {
        let args = ["--sample-vel-filter".to_string(), "off".to_string()];
        let o = FirmwareOptions::from_args(&args).unwrap();
        assert_eq!(o.sample_vel_filter, Some(false));
        assert!(o.summary().contains("sample-vel-filter=off"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(!e.synth_a.sample_vel_filter_loaded() && !e.synth_c.sample_vel_filter_loaded());
        assert!(FirmwareOptions::from_args(&args[..1]).is_err());
    }
}
