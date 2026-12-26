//! Ablated copies of a program file: one synth sub-system or the organ rotary off, so both sides of the full-sound
//! census render the same program without it. The part of a gap that leaves with the sub-system
//! belongs to it. Offline tooling only.

use super::synth_on;
use nord_core::cbin::{CbinFile, MorphDeltas, ProgramDecoded, SynthLayerDecoded};

/// What [`ablated_program_bytes`] can switch off: a sub-system of every synth layer, or the organ's
/// rotary (`rotary`, which leaves the organ source and its own processor).
pub const ABLATIONS: [&str; 4] = ["filter", "unison", "mod", "rotary"];

fn ablate(layer: &mut SynthLayerDecoded, kind: &str) -> Result<(), String> {
    match kind {
        "filter" => layer.filter_on = false,
        "unison" => layer.unison = 0,
        // LFO, vibrato, the filter envelope and the Osc envelope: the sound holds still
        "mod" => {
            layer.lfo_amount = 0.0;
            layer.lfo_amount_morph = MorphDeltas::default();
            layer.vibrato_mode = 0;
            layer.filter_env_amount = 0.0;
            layer.filter_env_amount_morph = MorphDeltas::default();
            layer.osc_env_amount = 0.0;
            layer.osc_env_amount_morph = MorphDeltas::default();
        }
        other => return Err(format!("unknown ablation '{other}' ({ABLATIONS:?})")),
    }
    Ok(())
}

/// `bytes` of a `.ns4p` with `kind` ([`ABLATIONS`]) off.
pub fn ablated_program_bytes(bytes: &[u8], kind: &str) -> Result<Vec<u8>, String> {
    let file = CbinFile::parse(bytes).map_err(|e| e.to_string())?;
    let mut p: ProgramDecoded = file.decode_program().map_err(|e| e.to_string())?;
    if kind == "rotary" {
        p.organ.rotary_enabled = false;
    } else {
        for layer in [
            &mut p.synth.layer_a,
            &mut p.synth.layer_b,
            &mut p.synth.layer_c,
        ] {
            ablate(layer, kind)?;
        }
    }
    Ok(p.to_cbin_file_like(&file)
        .map_err(|e| e.to_string())?
        .to_bytes())
}

/// The sounding synth layers under `mask`, e.g. `Va/1/Lp24/on/u2`, for grouping gaps.
pub fn synth_summary(p: &ProgramDecoded, mask: u8) -> Vec<String> {
    let layers = [&p.synth.layer_a, &p.synth.layer_b, &p.synth.layer_c];
    synth_on(p, layers, mask)
        .into_iter()
        .map(|(mode, l)| {
            let filter = if l.filter_on { "on" } else { "off" };
            format!(
                "{mode:?}/{}/{:?}/{filter}/u{}",
                l.osc_wave, l.filter_model, l.unison
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program() -> Vec<u8> {
        let mut p = ProgramDecoded::default();
        p.synth.layer_a.unison = 2;
        p.synth.layer_a.filter_on = true;
        p.synth.layer_a.lfo_amount = 0.5;
        p.to_cbin_file(1, 2).unwrap().to_bytes()
    }

    fn layer_a(bytes: &[u8]) -> SynthLayerDecoded {
        CbinFile::parse(bytes)
            .unwrap()
            .decode_program()
            .unwrap()
            .synth
            .layer_a
    }

    #[test]
    fn each_ablation_switches_off_only_its_sub_system() {
        let src = program();
        let f = layer_a(&ablated_program_bytes(&src, "filter").unwrap());
        assert!(!f.filter_on && f.unison == 2 && f.lfo_amount > 0.4);
        let u = layer_a(&ablated_program_bytes(&src, "unison").unwrap());
        assert!(u.filter_on && u.unison == 0);
        let m = layer_a(&ablated_program_bytes(&src, "mod").unwrap());
        assert!(m.filter_on && m.unison == 2 && m.lfo_amount == 0.0);
        assert!(ablated_program_bytes(&src, "nope").is_err());
    }

    #[test]
    fn the_rotary_ablation_switches_only_the_organ_rotary_off() {
        let mut p = ProgramDecoded::default();
        p.organ.rotary_enabled = true;
        p.synth.layer_a.unison = 2;
        let src = p.to_cbin_file(1, 2).unwrap().to_bytes();
        let out = ablated_program_bytes(&src, "rotary").unwrap();
        let out = CbinFile::parse(&out).unwrap().decode_program().unwrap();
        assert!(!out.organ.rotary_enabled);
        assert_eq!(out.synth.layer_a.unison, 2);
    }

    #[test]
    fn the_summary_names_the_sounding_synth_layers() {
        let mut p = ProgramDecoded::default();
        p.synth.layer_a.unison = 1;
        let s = synth_summary(&p, 1 << 4);
        assert_eq!(s.len(), 1);
        assert!(s[0].ends_with("/u1"), "{s:?}");
    }
}
