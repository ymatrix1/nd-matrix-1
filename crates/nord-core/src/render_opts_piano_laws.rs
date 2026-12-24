//! The piano level-law switches of the shared firmware options (`--firmware-piano-dyn-comp-law`,
//! `--firmware-piano-soft-release`, D1293; `--firmware-piano-string-res-gate`, D1373;
//! `--firmware-piano-extra-mute` and `--firmware-piano-harpsichord-touch`, D1403, on by default
//! since D<FLIP>; `--firmware-piano-release-time`, D1408). The other four are opt-in and in no
//! bundle. Plain field writes, safe between blocks.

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
            assert!(!o.piano_dyn_comp_law && !o.piano_soft_release && !o.piano_string_res_gate);
            assert!(!o.piano_release_time);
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
    fn each_opt_in_flag_reaches_both_layers_on_its_own() {
        let cases = [
            ("--firmware-piano-dyn-comp-law", "piano-dyn-comp-law"),
            ("--firmware-piano-soft-release", "piano-soft-release"),
            ("--firmware-piano-string-res-gate", "piano-string-res-gate"),
        ];
        for (index, (flag, label)) in cases.into_iter().enumerate() {
            let o = FirmwareOptions::from_args(&args(&[flag])).unwrap();
            assert!(o.summary().contains(label), "{label}");
            for exact in [false, true] {
                let mut e = Stage4Engine::new(48_000.0);
                if exact {
                    o.apply_exact(&mut e);
                } else {
                    o.apply_to(&mut e);
                }
                for p in [&e.piano_a, &e.piano_b] {
                    let got = [
                        p.firmware_dyn_comp_law,
                        p.firmware_soft_release,
                        p.firmware_string_res_gate,
                    ];
                    assert_eq!(got, std::array::from_fn(|i| i == index), "{flag} {exact}");
                }
            }
        }
    }

    #[test]
    fn extra_mute_and_harpsichord_touch_are_defaults_with_legacy_opt_outs() {
        for o in [FirmwareOptions::default(), FirmwareOptions::firmware_all()] {
            assert!(o.piano_extra_mute && o.piano_harpsichord_touch);
        }
        let legacy = FirmwareOptions::legacy_all();
        assert!(!legacy.piano_extra_mute && !legacy.piano_harpsichord_touch);
        let cases = [
            ("--legacy-piano-extra-mute", (false, true)),
            ("--legacy-piano-harpsichord-touch", (true, false)),
        ];
        for (flag, want) in cases {
            let firmware = flag.replace("--legacy-", "--firmware-");
            // The legacy flag wins over the explicit one.
            let o = FirmwareOptions::from_args(&args(&[&firmware, flag])).unwrap();
            assert!(o.summary().contains(&flag[2..]), "{flag}");
            for exact in [false, true] {
                let mut e = Stage4Engine::new(48_000.0);
                if exact {
                    o.apply_exact(&mut e);
                } else {
                    o.apply_to(&mut e);
                }
                for p in [&e.piano_a, &e.piano_b] {
                    let got = (p.firmware_extra_mute, p.firmware_harpsichord_touch);
                    assert_eq!(got, want, "{flag} {exact}");
                }
            }
        }
    }
}
