//! Store of the program-wide panel state: Layer on / off in both Layer Scenes, Transpose, the
//! organ Vibrato / Chorus switch and type, and the Keyboard Zone of each layer.
//!
//! Each is written only when it differs from what `apply_program` sets from the base, so an
//! unedited program stays bit identical (`program_export.rs`).
//!
//! Spec: `docs/specs/cbin-and-presets.md` section 5.7. Control thread only.

use super::panel_store::{curve_code, ExternValues, PanelValues};
use super::program::program_scene_masks;
use super::*;
use crate::cbin::ProgramDecoded;
use crate::organ::{OrganModel, ScannerMode};

/// The layer bits of each section in a scene mask: Organ, Piano, Synth.
const SECTIONS: [(u8, u8); 3] = [(0, 0b11), (2, 0b11), (4, 0b111)];

/// The stored vibrato type `0..=5` (V1, C1, V2, C2, V3, C3) of a scanner mode.
fn b3_type(mode: ScannerMode) -> Option<u8> {
    match mode {
        ScannerMode::Off => None,
        ScannerMode::V1 => Some(0),
        ScannerMode::C1 => Some(1),
        ScannerMode::V2 => Some(2),
        ScannerMode::C2 => Some(3),
        ScannerMode::V3 => Some(4),
        ScannerMode::C3 => Some(5),
    }
}

/// Writes `mask` into the scene: a section with a layer on gets its section bit and its layer
/// flags; a section with none on only loses its section bit, so the flags stay as stored.
fn write_scene(prog: &mut ProgramDecoded, mask: u8, second: bool) {
    let mut sections = 0u8;
    for (i, (shift, layers)) in SECTIONS.into_iter().enumerate() {
        let on = (mask >> shift) & layers;
        if on == 0 {
            continue;
        }
        // section enable bits: Organ 0b100, Piano 0b010, Synth 0b001
        sections |= 0b100 >> i;
        let bit = |n: u8| on & (1 << n) != 0;
        match (i, second) {
            (0, false) => {
                prog.organ.layer_a_enabled = bit(0);
                prog.organ.layer_b_enabled = bit(1);
            }
            (1, false) => {
                prog.piano.layer_a.enabled = bit(0);
                prog.piano.layer_b.enabled = bit(1);
            }
            (_, false) => {
                prog.synth.layer_a.enabled = bit(0);
                prog.synth.layer_b.enabled = bit(1);
                prog.synth.layer_c.enabled = bit(2);
            }
            (0, true) => prog.organ.enable_ii_mask = on,
            (1, true) => prog.piano.enable_ii_mask = on,
            (_, true) => prog.synth.enable_ii_mask = on,
        }
    }
    let g = &mut prog.global;
    if second {
        g.section_enable_ii = sections;
        g.scene_2_mask = mask;
    } else {
        g.section_enable_i = sections;
        g.scene_1_mask = mask;
    }
}

impl ProgramState {
    pub(super) fn export_panel(&self, prog: &mut ProgramDecoded) {
        self.export_scenes(prog);
        self.export_transpose(prog);
        self.export_vibrato(prog);
        prog.global.kb_zone = self.kb_zone;
        self.export_buses(prog);
        self.export_switches(prog);
    }

    fn export_switches(&self, prog: &mut ProgramDecoded) {
        let synth = [&self.synth_a, &self.synth_b, &self.synth_c];
        let sharing = self.fx_sharing;
        let now = PanelValues {
            sustain: self.sustain,
            organ_sustain: self.organ_sustain,
            pstick: self.pstick,
            synth_range: std::array::from_fn(|i| self.pstick_range[4 + i]),
            kb_hold: synth.map(|s| s.perf.kb_hold),
            hold_exclude: synth.map(|s| s.perf.kb_hold_exclude),
            global: [
                sharing.comp_global.is_some(),
                sharing.delay_global.is_some(),
                sharing.reverb_global.is_some(),
            ],
            aux_enabled: self.aux_kb.enabled,
            aux_curve: curve_code(self.aux_kb.curve),
            extern_layers: std::array::from_fn(|i| {
                ExternValues::new(
                    &self.extern_layers[i],
                    self.extern_velocity[i],
                    self.extern_devices[i],
                )
            }),
        };
        self.panel_baseline.export_into(&now, prog);
    }

    fn export_buses(&self, prog: &mut ProgramDecoded) {
        let Some(buses) = prog.global.audio_bus.as_mut() else {
            return;
        };
        for (source, (stored, &engine)) in buses.0.iter_mut().zip(&self.program_bus).enumerate() {
            if super::output_routing::engine_bus(source, *stored) != engine {
                *stored = engine;
            }
        }
    }

    fn export_scenes(&self, prog: &mut ProgramDecoded) {
        let (one, two) = program_scene_masks(prog);
        if self.scene.scene_1_mask != one {
            write_scene(prog, self.scene.scene_1_mask, false);
        }
        if self.scene.scene_2_mask != two {
            write_scene(prog, self.scene.scene_2_mask, true);
        }
    }

    /// A panel Transpose is added to the one the program already stores (both are heard,
    /// `effective_transpose`); Global Transpose is not a program setting.
    fn export_transpose(&self, prog: &mut ProgramDecoded) {
        if self.transpose == 0 {
            return;
        }
        let total =
            (self.stored_transpose + self.transpose).clamp(-TRANSPOSE_RANGE, TRANSPOSE_RANGE);
        prog.global.transpose = total;
        prog.global.transpose_enabled = total != 0;
    }

    fn export_vibrato(&self, prog: &mut ProgramDecoded) {
        let o = &mut prog.organ;
        let layers = [(&self.organ_a, false), (&self.organ_b, true)];
        for (layer, second) in layers {
            let on = if second { o.vibrato_on_b } else { o.vibrato_on };
            let mode = layer.scanner_mode;
            let loaded = o.scanner_mode(on);
            let vox = layer.model == OrganModel::Vox;
            // a Vox layer may have been loaded with the depth of the Vox type
            if mode == loaded || (vox && o.vox_scanner_mode(on) == Some(mode)) {
                continue;
            }
            let kind = b3_type(mode);
            if second {
                o.vibrato_on_b = kind.is_some();
            } else {
                o.vibrato_on = kind.is_some();
            }
            match kind {
                Some(k @ (0 | 2 | 4)) if vox => o.set_vox_vibrato_type(k / 2),
                Some(k) => o.vibrato_type = k,
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::CbinFile;

    fn base() -> (CbinFile, ProgramDecoded) {
        let file = ProgramDecoded::default().to_cbin_file(1, 2).unwrap();
        let prog = ProgramDecoded::from_cbin_file(&file).unwrap();
        (file, prog)
    }

    /// Edits a freshly loaded engine, stores it over the base and loads the file into another.
    fn stored(edit: impl FnOnce(&mut Stage4Engine)) -> (Stage4Engine, Stage4Engine) {
        let (file, prog) = base();
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&prog);
        edit(&mut e);
        let out = e.export_program(&prog).to_cbin_file_like(&file).unwrap();
        let out = CbinFile::parse(&out.to_bytes()).unwrap();
        let back = ProgramDecoded::from_cbin_file(&out).unwrap();
        let mut again = Stage4Engine::new(48_000.0);
        again.apply_program(&back);
        (e, again)
    }

    #[test]
    fn layers_switched_in_either_scene_are_stored() {
        let (e, again) = stored(|e| {
            e.scene.scene_1_mask = 0b010_1010; // Organ B, Piano B, Synth B
            e.scene.scene_2_mask = 0b000_0100; // Piano A alone
        });
        assert_eq!(again.scene.scene_1_mask, e.scene.scene_1_mask);
        assert_eq!(again.scene.scene_2_mask, e.scene.scene_2_mask);
    }

    #[test]
    fn a_panel_transpose_is_stored() {
        let (_, again) = stored(|e| e.set_transpose(-4));
        assert_eq!(again.effective_transpose(), -4);
    }

    #[test]
    fn vibrato_on_and_type_are_stored_per_layer() {
        let (_, again) = stored(|e| e.organ_b.scanner_mode = ScannerMode::C2);
        assert_eq!(again.organ_b.scanner_mode, ScannerMode::C2);
        assert_eq!(again.organ_a.scanner_mode, ScannerMode::Off);
    }

    #[test]
    fn a_vox_depth_is_stored_as_the_vox_type() {
        let (_, again) = stored(|e| {
            e.organ_a.model = OrganModel::Vox;
            e.organ_a.scanner_mode = ScannerMode::V2;
        });
        assert_eq!(again.organ_a.scanner_mode, ScannerMode::V2);
    }

    #[test]
    fn zones_are_stored() {
        let (e, again) = stored(|e| e.set_layer_zone_leds(LayerId::PianoB, 0b0100));
        assert_eq!(again.routing.kb_zone, e.routing.kb_zone);
    }
}
