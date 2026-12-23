//! The Dyn Comp, Soft Release and String Res gate switches of the shared firmware options
//! (`--firmware-piano-dyn-comp-law`, `--firmware-piano-soft-release`, D1293;
//! `--firmware-piano-string-res-gate`, D1373). All opt-in and in no bundle; plain field writes,
//! safe between blocks.

use crate::engine::Stage4Engine;

/// Applies the switches to both piano layers.
pub fn apply_piano_laws(
    engine: &mut Stage4Engine,
    dyn_comp_law: bool,
    soft_release: bool,
    string_res_gate: bool,
) {
    for piano in [&mut engine.piano_a, &mut engine.piano_b] {
        piano.firmware_dyn_comp_law = dyn_comp_law;
        piano.firmware_soft_release = soft_release;
        piano.firmware_string_res_gate = string_res_gate;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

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
    fn each_flag_reaches_both_layers_on_its_own() {
        for (flag, law, soft, label) in [
            (
                "--firmware-piano-dyn-comp-law",
                true,
                false,
                "piano-dyn-comp-law",
            ),
            (
                "--firmware-piano-soft-release",
                false,
                true,
                "piano-soft-release",
            ),
        ] {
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
                    let got = (p.firmware_dyn_comp_law, p.firmware_soft_release);
                    assert_eq!(got, (law, soft), "{flag} {exact}");
                }
            }
        }
    }
}
