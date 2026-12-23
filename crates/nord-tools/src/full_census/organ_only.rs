//! The organ-only copy of a program, so the organ of a mixed program can be compared alone.

use super::{engines, mute_piano, slug, sounding_mask};
use nord_core::cbin::{CbinFile, ProgramDecoded};
use serde_json::{json, Value};

/// Synth bit of `section_enable_i` / `_ii` (piano is `0b010`, organ `0b100`).
/// VERIFIED: `nord_core::engine::routing::default_layer_a`, checked by
/// `the_copy_sounds_the_organ_alone`.
const SYNTH_SECTION: u8 = 0b001;

/// File name stem of the organ-only renders of `entry`. It differs from the full program's, so a
/// work directory shared with a full census never reuses that run's oracle audio.
pub fn organ_only_slug(entry: &str) -> String {
    format!("{}__organ", slug(entry))
}

/// The copy is checked under the firmware routing, the only one the oracle models.
pub fn organ_only_routing(firmware_routing: bool) -> Result<(), String> {
    if firmware_routing {
        Ok(())
    } else {
        Err("--organ-only needs the firmware routing, not --legacy-routing".into())
    }
}

/// Switches the piano and synth layers off.
pub fn mute_all_but_organ(p: &mut ProgramDecoded) {
    mute_piano(p);
    p.synth.layer_a.enabled = false;
    p.synth.layer_b.enabled = false;
    p.synth.layer_c.enabled = false;
    p.global.scene_1_mask &= !0b111_0000;
    p.global.scene_2_mask &= !0b111_0000;
    // as for the piano, an enabled section with no layer bit still plays layer A
    p.global.section_enable_i &= !SYNTH_SECTION;
    p.global.section_enable_ii &= !SYNTH_SECTION;
}

/// `bytes` of a `.ns4p` with only its organ layers sounding. `Err` when the program has no
/// sounding organ or the written file still sounds another engine.
pub fn organ_only_bytes(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let file = CbinFile::parse(bytes).map_err(|e| e.to_string())?;
    let mut prog = file.decode_program().map_err(|e| e.to_string())?;
    if !engines(&prog).contains(&"organ") {
        return Err("the program has no sounding organ".into());
    }
    mute_all_but_organ(&mut prog);
    let out = prog
        .to_cbin_file_like(&file)
        .map_err(|e| e.to_string())?
        .to_bytes();
    let back = CbinFile::parse(&out)
        .and_then(|f| f.decode_program())
        .map_err(|e| e.to_string())?;
    match engines(&back).as_slice() {
        ["organ"] => Ok(out),
        other => Err(format!("the organ-only copy sounds {other:?}")),
    }
}

/// What splits the organ gaps of a census: the model and percussion flag of each sounding
/// layer (`a`, `b`, else null) and the section switches (B3 Bass is model `B3` with `bass`).
pub fn organ_summary(p: &ProgramDecoded) -> Value {
    let o = &p.organ;
    let mask = sounding_mask(p);
    let layer = |on: bool, model, bass: bool, drawbars: &[u8; 9], octave: i8| {
        on.then(|| {
            json!({"model": format!("{model:?}"), "bass": bass, "drawbars": drawbars,
                   "octave": octave})
        })
    };
    json!({
        "a": layer(mask & 1 != 0, o.model, o.b3_bass_a, &o.drawbars_a, o.layer_a_octave),
        "b": layer(mask & 2 != 0, o.model_b, o.b3_bass_b, &o.drawbars_b, o.layer_b_octave),
        // each layer has its own percussion set, as for the vibrato
        "percussion": [o.percussion_on, o.percussion_on_b],
        "vibrato": [o.vibrato_on, o.vibrato_on_b],
        "vibrato_type": o.vibrato_type,
        "rotary": o.rotary_enabled,
        "rotary_drive": o.rotary_drive,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(organ: bool) -> Vec<u8> {
        let mut p = ProgramDecoded::default();
        p.organ.layer_a_enabled = organ;
        p.piano.layer_a.enabled = true;
        p.synth.layer_a.enabled = true;
        p.global.section_enable_i = if organ { 0b111 } else { 0b011 };
        p.global.scene_1_mask = if organ { 0b001_0101 } else { 0b001_0100 };
        p.to_cbin_file(1, 2).unwrap().to_bytes()
    }

    #[test]
    fn the_copy_sounds_the_organ_alone() {
        let out = organ_only_bytes(&bytes(true)).unwrap();
        let back = CbinFile::parse(&out).unwrap().decode_program().unwrap();
        assert_eq!(engines(&back), ["organ"]);
        assert!(!back.piano.layer_a.enabled && !back.synth.layer_a.enabled);
    }

    #[test]
    fn the_summary_names_the_sounding_layers() {
        let out = organ_only_bytes(&bytes(true)).unwrap();
        let back = CbinFile::parse(&out).unwrap().decode_program().unwrap();
        let s = organ_summary(&back);
        assert_eq!(s["a"]["model"], "B3");
        assert!(s["b"].is_null());
        assert_eq!(s["rotary"], back.organ.rotary_enabled);
    }

    #[test]
    fn the_summary_reports_the_percussion_of_each_layer() {
        let mut p = ProgramDecoded::default();
        p.organ.percussion_on_b = true;
        assert_eq!(organ_summary(&p)["percussion"], json!([false, true]));
    }

    #[test]
    fn the_organ_only_renders_have_their_own_names_and_routing() {
        let entry = "Program/Bank A/B3 Shade.ns4p";
        assert_eq!(organ_only_slug(entry), "Bank_A__B3_Shade__organ");
        assert!(organ_only_routing(true).is_ok());
        assert!(organ_only_routing(false).is_err());
    }

    #[test]
    fn a_program_without_organ_is_refused() {
        assert!(organ_only_bytes(&bytes(false)).is_err());
    }
}
