//! The piano level-law switches of the shared firmware options (`--firmware-piano-dyn-comp-law`,
//! `--firmware-piano-soft-release`, D1293; `--firmware-piano-string-res-gate`, D1373;
//! `--firmware-piano-extra-mute` and `--firmware-piano-harpsichord-touch`, D1403, the latter on by
//! default since D1757;
//! `--firmware-piano-release-time`, D1408; the shaped release, on by default since D2162;
//! `--firmware-piano-keyup-rate`). The Dyn Comp law is on
//! by default since this batch (`--legacy-piano-dyn-comp-law`), the others but the harpsichord touch
//! are opt-in. Plain field writes,
//! safe between blocks. The shaped release also reads its tables on the first
//! switch-on of a layer that was not preloaded at engine setup.

use crate::engine::Stage4Engine;
use crate::render_opts::FirmwareOptions;

/// Applies the switches to both piano layers.
pub fn apply_piano_laws(engine: &mut Stage4Engine, options: &FirmwareOptions) {
    for piano in [&mut engine.piano_a, &mut engine.piano_b] {
        piano.firmware_dyn_comp_law = options.piano_dyn_comp_law;
        piano.firmware_soft_release = options.piano_soft_release;
        piano.firmware_extra_mute = options.piano_extra_mute;
        piano.firmware_harpsichord_touch = options.piano_harpsichord_touch;
        piano.firmware_string_res_gate = options.piano_string_res_gate;
        piano.firmware_release_time = options.piano_release_time;
        piano.firmware_key_up_rate = options.piano_key_up_rate;
        piano.firmware_half_pedal = options.piano_half_pedal;
        piano.firmware_deemphasis = options.piano_deemphasis;
        piano.set_firmware_shaped_release(options.piano_shaped_release);
        piano.set_firmware_clav_release(options.piano_clav_release);
        piano.set_firmware_resonance_voices(options.piano_resonance_voices);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn the_flags_are_off_in_every_bundle() {
        for o in [
            FirmwareOptions::default(),
            FirmwareOptions::firmware_all(),
            FirmwareOptions::legacy_all(),
        ] {
            assert!(!o.piano_soft_release && !o.piano_string_res_gate);
            assert!(!o.piano_extra_mute);
            assert!(!o.piano_release_time && !o.piano_key_up_rate);
            assert!(!o.piano_resonance_voices);
            assert!(!o.piano_half_pedal);
            assert!(!o.piano_deemphasis);
        }
    }

    #[test]
    fn the_string_res_gate_flag_reaches_both_layers() {
        let o = FirmwareOptions::from_args(&args(&["--firmware-piano-string-res-gate"])).unwrap();
        assert!(o.summary().contains("piano-string-res-gate"));
        for exact in [false, true] {
            let mut e = Stage4Engine::new(48_000.0);
            if exact {
                o.apply_exact(&mut e);
            } else {
                o.apply_to(&mut e);
            }
            assert!(e.piano_a.firmware_string_res_gate && e.piano_b.firmware_string_res_gate);
        }
    }

    #[test]
    fn the_release_time_flag_reaches_both_layers() {
        let o = FirmwareOptions::from_args(&args(&["--firmware-piano-release-time"])).unwrap();
        assert!(o.summary().contains("piano-release-time"));
        for exact in [false, true] {
            let mut e = Stage4Engine::new(48_000.0);
            if exact {
                o.apply_exact(&mut e);
            } else {
                o.apply_to(&mut e);
            }
            assert!(e.piano_a.firmware_release_time && e.piano_b.firmware_release_time);
        }
    }

    #[test]
    fn the_key_up_rate_flag_reaches_both_layers() {
        let o = FirmwareOptions::from_args(&args(&["--firmware-piano-keyup-rate"])).unwrap();
        assert!(o.summary().contains("piano-keyup-rate"));
        for exact in [false, true] {
            let mut e = Stage4Engine::new(48_000.0);
            if exact {
                o.apply_exact(&mut e);
            } else {
                o.apply_to(&mut e);
            }
            assert!(e.piano_a.firmware_key_up_rate && e.piano_b.firmware_key_up_rate);
        }
    }

    #[test]
    fn the_half_pedal_flag_reaches_both_layers() {
        let o = FirmwareOptions::from_args(&args(&["--firmware-piano-half-pedal"])).unwrap();
        assert!(o.summary().contains("piano-half-pedal"));
        for exact in [false, true] {
            let mut e = Stage4Engine::new(48_000.0);
            if exact {
                o.apply_exact(&mut e);
            } else {
                o.apply_to(&mut e);
            }
            assert!(e.piano_a.firmware_half_pedal && e.piano_b.firmware_half_pedal);
        }
    }

    #[test]
    fn the_shaped_release_flag_reaches_both_layers() {
        let o = FirmwareOptions::from_args(&args(&["--firmware-piano-shaped-release"])).unwrap();
        // the default since D2162: the old spelling changes and names nothing
        assert!(o.piano_shaped_release && !o.summary().contains("piano-shaped-release"));
        for exact in [false, true] {
            let mut e = Stage4Engine::new(48_000.0);
            if exact {
                o.apply_exact(&mut e);
            } else {
                o.apply_to(&mut e);
            }
            assert!(e.piano_a.firmware_shaped_release && e.piano_b.firmware_shaped_release);
        }
    }

    #[test]
    fn each_flag_reaches_both_layers_on_its_own() {
        let cases = [
            ("--firmware-piano-soft-release", "piano-soft-release"),
            ("--firmware-piano-extra-mute", "piano-extra-mute"),
            (
                "--firmware-piano-harpsichord-touch",
                "piano-harpsichord-touch",
            ),
            ("--firmware-piano-string-res-gate", "piano-string-res-gate"),
        ];
        for (index, (flag, label)) in cases.into_iter().enumerate() {
            let o = FirmwareOptions::from_args(&args(&[flag])).unwrap();
            // the harpsichord touch is the default: its old spelling changes and names nothing
            assert_eq!(
                o.summary().contains(label),
                label != "piano-harpsichord-touch",
                "{label}"
            );
            for exact in [false, true] {
                let mut e = Stage4Engine::new(48_000.0);
                if exact {
                    o.apply_exact(&mut e);
                } else {
                    o.apply_to(&mut e);
                }
                for p in [&e.piano_a, &e.piano_b] {
                    assert!(p.firmware_dyn_comp_law, "on by default");
                    let got = [
                        p.firmware_soft_release,
                        p.firmware_extra_mute,
                        p.firmware_harpsichord_touch,
                        p.firmware_string_res_gate,
                    ];
                    // the harpsichord touch is on by default, so it is on under every flag
                    assert_eq!(
                        got,
                        std::array::from_fn(|i| i == index || i == 2),
                        "{flag} {exact}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_deemphasis_flag_reaches_both_layers() {
        let o = FirmwareOptions::from_args(&args(&["--firmware-piano-deemphasis"])).unwrap();
        assert!(o.summary().contains("piano-deemphasis"));
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.piano_a.firmware_deemphasis && e.piano_b.firmware_deemphasis);
    }
}
