//! Ablated copies of a program file: one synth sub-system, the organ rotary, the reverb or Mod 1
//! off, so both sides of the full-sound
//! census render the same program without it. The part of a gap that leaves with the sub-system
//! belongs to it. Offline tooling only.

use super::{blocks, synth_on};
use nord_core::cbin::{CbinFile, MorphDeltas, ProgramDecoded, SynthLayerDecoded};

/// What [`ablated_program_bytes`] can switch off: a sub-system of every synth layer (`filter`,
/// `unison`, `mod`, `noarp`: the arpeggiator, `res0`: the filter resonance), every synth layer but
/// one (`a`, `b`, `c`), the organ's rotary (`rotary`, which leaves the organ source and its own
/// processor), or the reverb of every effect block (`reverb`, the other effects stay, so an amp
/// "To Rotary" keeps its Leslie), the Mod 1 unit of every effect block (`mod1`), or every organ and
/// synth layer, which leaves the piano alone (`pianosolo`). A comma list applies several (`a,noarp`), with at most one of
/// `a`, `b`, `c`: two would mute every synth layer.
pub const ABLATIONS: [&str; 12] = [
    "filter",
    "unison",
    "mod",
    "mod1",
    "rotary",
    "reverb",
    "noarp",
    "res0",
    "pianosolo",
    "a",
    "b",
    "c",
];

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
        "noarp" => layer.arp_enabled = false,
        "res0" => {
            layer.filter_resonance = 0.0;
            layer.filter_resonance_morph = MorphDeltas::default();
        }
        other => return Err(format!("unknown ablation '{other}' ({ABLATIONS:?})")),
    }
    Ok(())
}

/// `bytes` of a `.ns4p` with `kinds` (a comma list of [`ABLATIONS`]) off.
pub fn ablated_program_bytes(bytes: &[u8], kinds: &str) -> Result<Vec<u8>, String> {
    let file = CbinFile::parse(bytes).map_err(|e| e.to_string())?;
    let mut p: ProgramDecoded = file.decode_program().map_err(|e| e.to_string())?;
    let solos = kinds.split(',').filter(|k| matches!(*k, "a" | "b" | "c"));
    if solos.count() > 1 {
        return Err(format!("more than one solo layer in '{kinds}'"));
    }
    for kind in kinds.split(',') {
        ablate_program(&mut p, kind)?;
    }
    Ok(p.to_cbin_file_like(&file)
        .map_err(|e| e.to_string())?
        .to_bytes())
}

fn ablate_program(p: &mut ProgramDecoded, kind: &str) -> Result<(), String> {
    let synth = &mut p.synth;
    let layers = [&mut synth.layer_a, &mut synth.layer_b, &mut synth.layer_c];
    match kind {
        "rotary" => p.organ.rotary_enabled = false,
        "reverb" => {
            for block in blocks(p) {
                block.reverb_enabled = false;
            }
        }
        "mod1" => {
            for block in blocks(p) {
                block.mod1_enabled = false;
            }
        }
        "pianosolo" => {
            p.organ.layer_a_enabled = false;
            p.organ.layer_b_enabled = false;
            for layer in layers {
                layer.enabled = false;
            }
        }
        "a" | "b" | "c" => {
            for (name, layer) in ["a", "b", "c"].into_iter().zip(layers) {
                layer.enabled &= name == kind;
            }
        }
        _ => {
            for layer in layers {
                ablate(layer, kind)?;
            }
        }
    }
    Ok(())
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
    fn a_solo_layer_and_a_list_combine() {
        let mut p = ProgramDecoded::default();
        for layer in [
            &mut p.synth.layer_a,
            &mut p.synth.layer_b,
            &mut p.synth.layer_c,
        ] {
            layer.enabled = true;
            layer.arp_enabled = true;
            layer.filter_resonance = 1.0;
        }
        let src = p.to_cbin_file(1, 2).unwrap().to_bytes();
        let out = ablated_program_bytes(&src, "b,noarp,res0").unwrap();
        let s = CbinFile::parse(&out)
            .unwrap()
            .decode_program()
            .unwrap()
            .synth;
        assert!(!s.layer_a.enabled && s.layer_b.enabled && !s.layer_c.enabled);
        assert!(!s.layer_b.arp_enabled && s.layer_b.filter_resonance == 0.0);
        assert!(ablated_program_bytes(&src, "b,nope").is_err());
        assert!(ablated_program_bytes(&src, "a,b").is_err());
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
    fn the_reverb_ablation_keeps_the_other_effects() {
        let mut p = ProgramDecoded::default();
        p.organ.fx.reverb_enabled = true;
        p.synth.fx_b.reverb_enabled = true;
        p.synth.fx_b.amp_enabled = true;
        let src = p.to_cbin_file(1, 2).unwrap().to_bytes();
        let out = ablated_program_bytes(&src, "reverb").unwrap();
        let out = CbinFile::parse(&out).unwrap().decode_program().unwrap();
        assert!(!out.organ.fx.reverb_enabled && !out.synth.fx_b.reverb_enabled);
        assert!(out.synth.fx_b.amp_enabled);
    }

    #[test]
    fn the_mod1_ablation_keeps_the_other_effects() {
        let mut p = ProgramDecoded::default();
        p.organ.fx.mod1_enabled = true;
        p.synth.fx_b.mod1_enabled = true;
        p.synth.fx_b.reverb_enabled = true;
        let src = p.to_cbin_file(1, 2).unwrap().to_bytes();
        let out = ablated_program_bytes(&src, "mod1").unwrap();
        let out = CbinFile::parse(&out).unwrap().decode_program().unwrap();
        assert!(!out.organ.fx.mod1_enabled && !out.synth.fx_b.mod1_enabled);
        assert!(out.synth.fx_b.reverb_enabled);
    }

    #[test]
    fn the_piano_solo_ablation_silences_organ_and_synth_only() {
        let mut p = ProgramDecoded::default();
        p.organ.layer_a_enabled = true;
        p.synth.layer_c.enabled = true;
        p.piano.layer_a.enabled = true;
        let src = p.to_cbin_file(1, 2).unwrap().to_bytes();
        let out = ablated_program_bytes(&src, "pianosolo").unwrap();
        let out = CbinFile::parse(&out).unwrap().decode_program().unwrap();
        assert!(!out.organ.layer_a_enabled && !out.synth.layer_c.enabled);
        assert!(out.piano.layer_a.enabled);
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
