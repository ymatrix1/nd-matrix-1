//! The organ switches of the shared firmware options: `--organ-key-click on|off`,
//! `--b3-key-weights on|off` (the firmware key taper,
//! `organ/b3_key_taper.rs`), `--b3-percussion-weights on|off` (`organ/b3_perc_weights.rs`),
//! `--b3-wheel-law on|off` (the firmware leakage and Click Level curve, `organ/b3_wheel_law.rs`)
//! `--vox-vibrato-program on|off` (`engine/vox_vibrato.rs`),
//! `--leslie-program-fields on|off` (`engine/rotary_program.rs`) and `--vox-key-queue on|off`
//! (`organ/vox_queue.rs`), and `--pipe2-wave on|off` (`organ/pipe2_wave.rs`).
//!
//! The native organ adds a bandpass noise burst on note-on / note-off (`organ/keyclick.rs`,
//! ASSUMED, TD-04) that the firmware organ lane does not produce (the LLE lane has no energy
//! above 2 kHz, `docs/research/organ-hf-gap.md`). `None` leaves the engine default (on);
//! `Some(false)` switches it off on both organ layers. Plain field writes, safe between blocks.

use crate::engine::Stage4Engine;

impl Stage4Engine {
    /// Installs the tables that are on by default with a readable OS update file (the synth stage
    /// Unison, D1666, the wheel
    /// law, D1152, the key taper, D1158, the percussion key weights, D1314a, the
    /// `Pipe2` wave, D1314b, and the Pipe wheel steps). A real-time host calls this while it builds the
    /// engine: the first firmware options then find the tables loaded, so the audio thread reads
    /// no file and takes no cache lock. Setup-time call. Does nothing without the file.
    pub fn preload_default_organ_tables(&mut self) {
        if matches!(crate::organ::b3_wheel_law_status(), Ok(true)) {
            apply_b3_wheel_law(self, Some(true));
        }
        if matches!(crate::organ::b3_key_weights_status(), Ok(true)) {
            apply_b3_key_weights(self, Some(true));
        }
        if matches!(crate::organ::b3_perc_weights_status(), Ok(true)) {
            apply_b3_percussion_weights(self, Some(true));
        }
        if matches!(crate::organ::pipe2_wave_status(), Ok(true)) {
            apply_pipe2_wave(self, Some(true));
        }
        if matches!(crate::organ::pipe_steps_status(), Ok(true)) {
            crate::render_opts::apply_pipe_steps(self, Some(true));
        }
        let env = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV).ok();
        if matches!(crate::synth::load_start_phases(env.as_deref()), Ok(Some(_))) {
            crate::synth::attach_start_phases(self, env.as_deref());
            for layer in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
                layer.stage_unison = true;
            }
        }
    }
}

impl crate::render_opts::FirmwareOptions {
    /// Sets the file backed organ tables that are on by default with a readable OS update file
    /// (the wheel law, the key taper, the percussion key weights, the `Pipe2` wave, the Pipe
    /// wheel steps and the B3 scanner sections) where the options leave them unset, as `from_args` does. For presets built from [`Self::firmware_all`], which
    /// `apply_exact` would otherwise turn off. Setup-time call: it reads the file.
    pub fn with_default_organ_tables(self) -> Self {
        self.with_organ_tables_of(std::env::var("NS4_WAVE_TABLES").ok().as_deref())
    }

    pub(crate) fn with_organ_tables_of(mut self, env: Option<&str>) -> Self {
        type Status = fn(Option<&str>) -> Result<bool, String>;
        let on =
            |status: Status| default_with_image(false, env, || matches!(status(env), Ok(true)));
        self.b3_wheel_law = self
            .b3_wheel_law
            .or_else(|| on(crate::organ::b3_wheel_law_status_of));
        self.b3_key_weights = self
            .b3_key_weights
            .or_else(|| on(crate::organ::b3_key_weights_status_of));
        self.b3_percussion_weights = self
            .b3_percussion_weights
            .or_else(|| on(crate::organ::b3_perc_weights_status_of));
        self.pipe2_wave = self
            .pipe2_wave
            .or_else(|| on(crate::organ::pipe2_wave_status_of));
        self.pipe_steps = self
            .pipe_steps
            .or_else(|| on(crate::organ::pipe_steps_status_of));
        // D1666: the synth stage Unison follows the same rule
        self.synth_stage_unison |= default_with_image(self.legacy_synth_stage_unison, env, || {
            matches!(crate::synth::load_start_phases(env), Ok(Some(_)))
        })
        .is_some();
        self.b3_scanner_only = self
            .b3_scanner_only
            .or_else(|| on(crate::organ::b3_bass_firmware_status_of));
        self
    }
}

/// Applies `--pipe2-wave` to both organ layers (`None` leaves the engine untouched).
pub fn apply_pipe2_wave(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        for organ in [&mut engine.organ_a, &mut engine.organ_b] {
            if on != organ.pipe2_wave_loaded() {
                organ.set_pipe2_wave(on);
            }
        }
    }
}

/// `--b3-weight-step`: both organ layers (D1979).
pub fn apply_b3_weight_step(engine: &mut Stage4Engine, on: bool) {
    engine.organ_a.b3_weight_step = on;
    engine.organ_b.b3_weight_step = on;
}

/// Applies `--pipe-key-click` to both organ layers (`None` leaves the engine untouched).
pub fn apply_pipe_key_click(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.pipe_synthetic_click = on;
        engine.organ_b.pipe_synthetic_click = on;
    }
}

/// Applies `--organ-key-click` to both organ layers (`None` leaves the engine untouched).
pub fn apply_organ_key_click(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.key_click_enabled = on;
        engine.organ_b.key_click_enabled = on;
    }
}

/// The value of `--b3-wheel-law` (D1152), `--b3-key-weights` (D1158) and
/// `--b3-percussion-weights` (D1314a) when no flag is given: on when `NS4_WAVE_TABLES` (`env`)
/// names an OS update file the table can be read from, unset otherwise. `--legacy-all` keeps the
/// native weights. `loadable` reads the file, so it is asked only when the variable is set.
pub(crate) fn default_with_image(
    legacy_all: bool,
    env: Option<&str>,
    loadable: impl FnOnce() -> bool,
) -> Option<bool> {
    let named = env.is_some_and(|v| !v.trim().is_empty());
    (!legacy_all && named && loadable()).then_some(true)
}

/// Applies `--b3-wheel-law` to both organ layers (`None` leaves the engine untouched). A layer
/// already in the asked state is left alone: the standalone applies its options again on the audio
/// thread, and the setter reads the environment and locks the table cache.
pub fn apply_b3_wheel_law(engine: &mut Stage4Engine, on: Option<bool>) {
    let Some(on) = on else { return };
    for organ in [&mut engine.organ_a, &mut engine.organ_b] {
        if on != organ.b3_wheel_law_loaded() {
            organ.set_b3_wheel_law(on);
        }
    }
}

/// Applies `--b3-key-weights` to both organ layers (`None` leaves the engine untouched). A layer
/// already in the asked state is left alone: the standalone applies its options again on the audio
/// thread, and the setter reads the environment and locks the table cache.
pub fn apply_b3_key_weights(engine: &mut Stage4Engine, on: Option<bool>) {
    let Some(on) = on else { return };
    for organ in [&mut engine.organ_a, &mut engine.organ_b] {
        if on != organ.b3_key_weights_loaded() {
            organ.set_b3_key_weights(on);
        }
    }
}

/// Applies `--b3-percussion-weights` to both organ layers, like [`apply_b3_wheel_law`].
pub fn apply_b3_percussion_weights(engine: &mut Stage4Engine, on: Option<bool>) {
    let Some(on) = on else { return };
    for organ in [&mut engine.organ_a, &mut engine.organ_b] {
        if on != organ.b3_percussion_weights_loaded() {
            organ.set_b3_percussion_weights(on);
        }
    }
}

/// Applies `--vox-vibrato-program` (`None` leaves the engine untouched).
pub fn apply_vox_vibrato(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.set_vox_vibrato_from_program(on);
    }
}

/// Applies `--leslie-program-fields` (`None` leaves the engine untouched).
pub fn apply_leslie_program_fields(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.set_rotary_program_fields(on);
    }
}

/// Applies `--vox-key-queue` to both organ layers (`None` leaves the engine untouched).
pub fn apply_vox_key_queue(engine: &mut Stage4Engine, on: Option<bool>) {
    if let Some(on) = on {
        engine.organ_a.set_vox_key_queue(on);
        engine.organ_b.set_vox_key_queue(on);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pipe2_wave_option_parses_and_is_off_by_default() {
        use super::*;
        use crate::render_opts::FirmwareOptions;
        assert_eq!(FirmwareOptions::default().pipe2_wave, None);
        let args = |v: &str| vec!["--pipe2-wave".to_string(), v.to_string()];
        let off = FirmwareOptions::from_args(&args("off")).unwrap();
        assert!(off.pipe2_wave == Some(false) && off.summary().contains("pipe2-wave=off"));
        assert!(FirmwareOptions::from_args(&args("maybe")).is_err());
        let mut e = Stage4Engine::new(48_000.0);
        apply_pipe2_wave(&mut e, off.pipe2_wave);
        apply_pipe2_wave(&mut e, None);
        assert!(!e.organ_a.pipe2_wave_loaded() && !e.organ_b.pipe2_wave_loaded());
    }

    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn an_explicit_taper_on_wins_over_legacy_all() {
        let args = ["--legacy-all", "--b3-key-weights", "on"].map(String::from);
        let parsed = FirmwareOptions::from_args(&args);
        if matches!(crate::organ::b3_key_weights_status(), Ok(true)) {
            assert_eq!(parsed.unwrap().b3_key_weights, Some(true));
        } else {
            // without an OS update file the explicit request is refused, not dropped
            assert!(parsed.is_err());
        }
    }

    #[test]
    fn the_default_organ_tables_need_a_readable_file_and_keep_an_explicit_choice() {
        let asked = FirmwareOptions {
            b3_key_weights: Some(false),
            ..FirmwareOptions::firmware_all()
        };
        for env in [None, Some("/nonexistent/update.exe")] {
            let o = asked.with_organ_tables_of(env);
            assert_eq!(
                (o.b3_wheel_law, o.b3_key_weights, o.b3_percussion_weights),
                (None, Some(false), None),
                "{env:?}"
            );
        }
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn none_keeps_the_default_and_off_reaches_both_layers() {
        let mut e = Stage4Engine::new(48_000.0);
        apply_organ_key_click(&mut e, None);
        assert!(e.organ_a.key_click_enabled && e.organ_b.key_click_enabled);
        apply_organ_key_click(&mut e, Some(false));
        assert!(!e.organ_a.key_click_enabled && !e.organ_b.key_click_enabled);
        apply_organ_key_click(&mut e, Some(true));
        assert!(e.organ_a.key_click_enabled && e.organ_b.key_click_enabled);
    }

    #[test]
    fn the_wheel_law_defaults_on_only_with_a_readable_update_file() {
        assert_eq!(
            default_with_image(false, Some("os.zip"), || true),
            Some(true)
        );
        assert_eq!(default_with_image(false, Some("os.zip"), || false), None);
        assert_eq!(default_with_image(true, Some("os.zip"), || true), None);
        for env in [None, Some(""), Some("  ")] {
            assert_eq!(default_with_image(false, env, || panic!("not asked")), None);
        }
        // an explicit flag beats the default
        let off = FirmwareOptions::from_args_with_env(&args(&["--b3-wheel-law", "off"]), None);
        assert_eq!(off.unwrap().b3_wheel_law, Some(false));
    }

    #[test]
    fn a_readable_update_file_turns_the_wheel_law_on_by_default() {
        // Needs the OS update file, like the other file-gated tests here.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let parse = |a: &[&str]| FirmwareOptions::from_args_with_env(&args(a), Some(&path));
        assert_eq!(parse(&[]).unwrap().b3_wheel_law, Some(true));
        let off = parse(&["--b3-wheel-law", "off"]).unwrap();
        assert_eq!(off.b3_wheel_law, Some(false));
    }

    #[test]
    fn the_wheel_law_is_unset_without_an_update_file_and_parses() {
        assert_eq!(FirmwareOptions::default().b3_wheel_law, None);
        let o = FirmwareOptions::from_args(&args(&["--b3-wheel-law", "off"])).unwrap();
        assert_eq!(o.b3_wheel_law, Some(false));
        assert!(o.summary().contains("b3-wheel-law=off"));
        assert!(FirmwareOptions::from_args(&args(&["--b3-wheel-law", "x"])).is_err());
        // without an OS update file "on" must fail instead of reporting a law it cannot apply
        if std::env::var_os("NS4_WAVE_TABLES").is_none() {
            assert!(FirmwareOptions::from_args(&args(&["--b3-wheel-law", "on"])).is_err());
        }
        let mut e = Stage4Engine::new(48_000.0);
        apply_b3_wheel_law(&mut e, Some(false));
        assert!(!e.organ_a.b3_wheel_law_loaded() && !e.organ_b.b3_wheel_law_loaded());
    }

    #[test]
    fn the_vox_vibrato_switch_is_on_by_default_and_parses() {
        assert_eq!(FirmwareOptions::default().vox_vibrato_program, Some(true));
        let o = FirmwareOptions::from_args(&args(&["--vox-vibrato-program", "off"])).unwrap();
        assert_eq!(o.vox_vibrato_program, Some(false));
        assert!(o.summary().contains("vox-vibrato-program=off"));
        assert!(FirmwareOptions::from_args(&args(&["--vox-vibrato-program", "x"])).is_err());
    }

    #[test]
    fn the_vox_key_queue_is_on_by_default_and_the_switch_reaches_both_layers() {
        assert_eq!(FirmwareOptions::default().vox_key_queue, None);
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.organ_a.vox_key_queue() && e.organ_b.vox_key_queue());
        let off = FirmwareOptions::from_args(&args(&["--vox-key-queue", "off"])).unwrap();
        off.apply_to(&mut e);
        assert!(!e.organ_a.vox_key_queue() && !e.organ_b.vox_key_queue());
        let o = FirmwareOptions::from_args(&args(&["--vox-key-queue", "on"])).unwrap();
        assert_eq!(o.vox_key_queue, Some(true));
        assert!(o.summary().contains("vox-key-queue=on"));
        o.apply_to(&mut e);
        assert!(e.organ_a.vox_key_queue() && e.organ_b.vox_key_queue());
    }

    #[test]
    fn the_flag_parses_and_is_unset_by_default() {
        assert_eq!(FirmwareOptions::default().organ_key_click, None);
        let o = FirmwareOptions::from_args(&args(&["--organ-key-click", "off"])).unwrap();
        assert_eq!(o.organ_key_click, Some(false));
        assert!(o.summary().contains("organ-key-click=off"));
        assert!(FirmwareOptions::from_args(&args(&["--organ-key-click", "x"])).is_err());
    }

    #[test]
    fn off_changes_the_note_on_transient_of_a_b3_render() {
        let render = |click: Option<bool>| {
            let mut e = Stage4Engine::new(48_000.0);
            apply_organ_key_click(&mut e, click);
            e.handle_midi(crate::midi::MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            });
            let (mut l, mut r) = (vec![0.0f32; 480], vec![0.0f32; 480]);
            e.process_block(&mut l, &mut r);
            l
        };
        assert_ne!(render(None), render(Some(false)));
    }

    #[test]
    fn the_weight_step_is_opt_in_and_apply_exact_restores_the_default() {
        let parse = |v: &[&str]| FirmwareOptions::from_args(&args(v)).unwrap();
        for off in [
            parse(&[]),
            parse(&["--b3-weight-step", "off"]),
            parse(&["--firmware-all"]),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!off.b3_weight_step, "{}", off.summary());
        }
        let o = parse(&["--b3-weight-step", "on"]);
        assert!(o.b3_weight_step && o.summary().contains("b3-weight-step"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.organ_a.b3_weight_step && e.organ_b.b3_weight_step);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.organ_a.b3_weight_step && !e.organ_b.b3_weight_step);
    }

    #[test]
    fn apply_exact_turns_the_click_off_and_restores_it() {
        let mut e = Stage4Engine::new(48_000.0);
        let off = FirmwareOptions {
            organ_key_click: Some(false),
            ..FirmwareOptions::default()
        };
        off.apply_exact(&mut e);
        assert!(!e.organ_a.key_click_enabled && !e.organ_b.key_click_enabled);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.organ_a.key_click_enabled && e.organ_b.key_click_enabled);
    }

    #[test]
    fn stage_unison_needs_a_readable_update_file_or_the_opt_in() {
        let parse = |a: &[&str]| FirmwareOptions::from_args_with_env(&args(a), None).unwrap();
        assert!(!parse(&[]).synth_stage_unison, "no file: unchanged");
        assert!(parse(&["--synth-stage-unison"]).synth_stage_unison);
        let off = parse(&["--legacy-synth-stage-unison"]);
        assert!(off.legacy_synth_stage_unison);
        assert!(off.summary().contains("legacy-synth-stage-unison"));
        assert!(FirmwareOptions::legacy_all().legacy_synth_stage_unison);
        let both = parse(&["--synth-stage-unison", "--legacy-synth-stage-unison"]);
        assert!(!both.synth_stage_unison, "the opt-out wins");
        assert!(parse(&["--legacy-all", "--synth-stage-unison"]).synth_stage_unison);
        // the opt-out keeps the file from switching it on
        assert!(!off.with_organ_tables_of(Some("os.zip")).synth_stage_unison);
    }

    #[test]
    fn the_key_taper_defaults_on_only_with_a_readable_update_file() {
        assert_eq!(
            default_with_image(false, Some("os.zip"), || true),
            Some(true)
        );
        assert_eq!(default_with_image(false, Some("os.zip"), || false), None);
        assert_eq!(default_with_image(true, Some("os.zip"), || true), None);
        for env in [None, Some(""), Some("  ")] {
            assert_eq!(default_with_image(false, env, || panic!("not asked")), None);
        }
        // an explicit flag beats the default
        let off = FirmwareOptions::from_args_with_env(&args(&["--b3-key-weights", "off"]), None);
        assert_eq!(off.unwrap().b3_key_weights, Some(false));
    }

    #[test]
    fn a_readable_update_file_turns_the_key_taper_on_by_default() {
        // Needs the OS update file, like the other file-gated tests here.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let parse = |a: &[&str]| FirmwareOptions::from_args_with_env(&args(a), Some(&path));
        let on = parse(&[]).unwrap();
        assert_eq!(on.b3_key_weights, Some(true));
        assert_eq!(parse(&["--legacy-all"]).unwrap().b3_key_weights, None);
        let mut e = Stage4Engine::new(48_000.0);
        on.apply_to(&mut e);
        assert!(e.organ_a.b3_key_weights_loaded() && e.organ_b.b3_key_weights_loaded());
    }

    #[test]
    fn preloading_installs_the_default_tables_exactly_when_the_file_is_readable() {
        let mut e = Stage4Engine::new(48_000.0);
        e.preload_default_organ_tables();
        let taper = matches!(crate::organ::b3_key_weights_status(), Ok(true));
        let law = matches!(crate::organ::b3_wheel_law_status(), Ok(true));
        let perc = matches!(crate::organ::b3_perc_weights_status(), Ok(true));
        let steps = matches!(crate::organ::pipe_steps_status(), Ok(true));
        for organ in [&e.organ_a, &e.organ_b] {
            assert_eq!(organ.pipe_steps_loaded(), steps);
            assert_eq!(organ.b3_key_weights_loaded(), taper);
            assert_eq!(organ.b3_wheel_law_loaded(), law);
            assert_eq!(organ.b3_percussion_weights_loaded(), perc);
        }
        // an opt-out that arrives afterwards still wins
        apply_b3_key_weights(&mut e, Some(false));
        assert!(!e.organ_a.b3_key_weights_loaded() && !e.organ_b.b3_key_weights_loaded());
    }

    #[test]
    fn the_b3_key_weights_switch_is_unset_without_an_update_file() {
        assert_eq!(FirmwareOptions::default().b3_key_weights, None);
        let o = FirmwareOptions::from_args(&args(&["--b3-key-weights", "off"])).unwrap();
        assert_eq!(o.b3_key_weights, Some(false));
        assert!(o.summary().contains("b3-key-weights=off"));
        assert!(FirmwareOptions::from_args(&args(&["--b3-key-weights", "x"])).is_err());
        let mut e = Stage4Engine::new(48_000.0);
        apply_b3_key_weights(&mut e, Some(false));
        assert!(!e.organ_a.b3_key_weights_loaded() && !e.organ_b.b3_key_weights_loaded());
    }

    /// Runs only with an OS update file (`NS4_WAVE_TABLES`, local, never committed).
    #[test]
    fn on_changes_the_percussion_render_and_off_restores_it() {
        if std::env::var_os("NS4_WAVE_TABLES").is_none() {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        }
        let on = FirmwareOptions::from_args(&args(&["--b3-percussion-weights", "on"])).unwrap();
        let render = |weights: Option<bool>| {
            let mut e = Stage4Engine::new(48_000.0);
            e.organ_a.tonewheel_source = crate::organ::ToneWheelSource::B3Wheels;
            e.organ_a.percussion_enabled = true;
            apply_b3_percussion_weights(&mut e, weights);
            e.handle_midi(crate::midi::MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            });
            let (mut l, mut r) = (vec![0.0f32; 4800], vec![0.0f32; 4800]);
            e.process_block(&mut l, &mut r);
            l
        };
        let plain = render(None);
        assert_ne!(render(on.b3_percussion_weights), plain);
        assert_eq!(render(Some(false)), plain);
    }

    #[test]
    fn the_b3_percussion_weights_switch_is_off_by_default_and_parses() {
        assert_eq!(FirmwareOptions::default().b3_percussion_weights, None);
        let args_off = args(&["--b3-percussion-weights", "off"]);
        let o = FirmwareOptions::from_args(&args_off).unwrap();
        assert_eq!(o.b3_percussion_weights, Some(false));
        assert!(o.summary().contains("b3-percussion-weights=off"));
        assert!(FirmwareOptions::from_args(&args(&["--b3-percussion-weights", "x"])).is_err());
        if std::env::var_os("NS4_WAVE_TABLES").is_none() {
            let on = args(&["--b3-percussion-weights", "on"]);
            assert!(FirmwareOptions::from_args(&on).is_err());
        }
        let mut e = Stage4Engine::new(48_000.0);
        apply_b3_percussion_weights(&mut e, Some(false));
        assert!(!e.organ_a.b3_percussion_weights_loaded());
        assert!(!e.organ_b.b3_percussion_weights_loaded());
    }
    /// Opt-in: `--farfisa-processor on` brings the generator's vibrato LFO with it, with its own
    /// off switch; the defaults set neither.
    #[test]
    fn the_farfisa_processor_switch_brings_the_lfo_and_the_default_sets_neither() {
        let parse = |a: &[&str]| {
            let o = FirmwareOptions::from_args_with_env(&args(a), None).unwrap();
            (o.farfisa_processor, o.farfisa_vibrato)
        };
        assert_eq!(parse(&[]), (None, None));
        assert_eq!(parse(&["--legacy-all"]), (None, None));
        assert_eq!(parse(&["--farfisa-processor", "off"]), (Some(false), None));
        if std::env::var_os("NS4_WAVE_TABLES").is_some() {
            return; // an explicit `on` checks the named file, not the `None` passed here
        }
        assert_eq!(
            parse(&["--farfisa-processor", "on"]),
            (Some(true), Some(true))
        );
        assert_eq!(
            parse(&["--farfisa-processor", "on", "--farfisa-vibrato", "off"]),
            (Some(true), Some(false))
        );
    }

    /// D1827: unset options take the scanner sections only with a readable file, never under
    /// `--legacy-all`, and an explicit `off` wins.
    #[test]
    fn the_scanner_sections_default_follows_the_update_file_and_keeps_the_opt_outs() {
        let parse = |a: &[&str], env: Option<&str>| {
            FirmwareOptions::from_args_with_env(&args(a), env).unwrap()
        };
        assert_eq!(parse(&[], None).b3_scanner_only, None);
        let Ok(file) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let env = Some(file.as_str());
        assert_eq!(parse(&[], env).b3_scanner_only, Some(true));
        assert_eq!(parse(&["--legacy-all"], env).b3_scanner_only, None);
        let off = parse(&["--b3-scanner-only", "off"], env);
        assert_eq!(off.b3_scanner_only, Some(false));
        assert_eq!(
            FirmwareOptions::default()
                .with_organ_tables_of(env)
                .b3_scanner_only,
            Some(true)
        );
        let mut e = Stage4Engine::new(48_000.0);
        e.reserve_audio_stages();
        parse(&[], env).apply_exact(&mut e);
        assert!(e.organ_a.b3_scanner_only_on() && e.organ_b.b3_scanner_only_on());
        off.apply_exact(&mut e);
        assert!(!e.organ_a.b3_scanner_only_on());
    }
}

#[cfg(test)]
mod pipe_key_click_tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn the_option_parses_and_reaches_both_layers() {
        assert_eq!(FirmwareOptions::default().pipe_key_click, None);
        let args = |v: &str| vec!["--pipe-key-click".to_string(), v.to_string()];
        let off = FirmwareOptions::from_args(&args("off")).unwrap();
        assert!(off.summary().contains("pipe-key-click=off"));
        assert!(FirmwareOptions::from_args(&args("maybe")).is_err());
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(!e.organ_a.pipe_synthetic_click && !e.organ_b.pipe_synthetic_click);
        // the exact set restores the default
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(e.organ_a.pipe_synthetic_click && e.organ_b.pipe_synthetic_click);
    }
}
