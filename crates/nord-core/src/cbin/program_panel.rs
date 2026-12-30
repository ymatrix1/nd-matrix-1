//! Panel settings of the global program header: Layer Scene, Aux KB, FX enable and the two pedal
//! switches (`Edt_Com_k*`).
//!
//! Spec: `docs/specs/cbin-and-presets.md` (Global Program Header), evidence
//! `docs/research/program-recall-fields.md`.

use serde::{Deserialize, Serialize};

use super::bitstream::BitReader;
use super::container::CbinError;

/// `(bit, width)` of Layer Scene, Aux KB velocity curve, Aux KB enable, FX enable, pedal tap and
/// pedal Layer Scene.
/// VERIFIED (Layer Scene, Aux KB enable, FX enable): firmware recall of a patched program,
/// `python tools/arm_program_fields.py`. EMPIRICAL (the other three): the recall holds no value
/// cell for them; their bits follow from the verified neighbours and the firmware field order.
pub(super) const FIELDS: [(usize, usize); 6] =
    [(290, 1), (291, 2), (293, 1), (315, 1), (316, 1), (317, 1)];

/// The settings as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelProgram {
    /// Layer Scene II is the active one.
    pub layer_scene_ii: bool,
    /// Aux KB velocity curve: Soft, Medium, Hard.
    pub aux_kb_curve: u8,
    pub aux_kb_enabled: bool,
    pub fx_enabled: bool,
    pub pedal_tap: bool,
    pub pedal_layer_scene: bool,
}

impl Default for PanelProgram {
    /// VERIFIED: the firmware defaults of `arm-edit-params.csv`, checked by
    /// `tests::defaults_are_the_firmware_edit_table_defaults`.
    fn default() -> Self {
        Self {
            layer_scene_ii: false,
            aux_kb_curve: 1,
            aux_kb_enabled: false,
            fx_enabled: true,
            pedal_tap: false,
            pedal_layer_scene: false,
        }
    }
}

impl PanelProgram {
    /// The values in [`FIELDS`] order.
    pub(super) fn values(&self) -> [u8; 6] {
        [
            u8::from(self.layer_scene_ii),
            self.aux_kb_curve,
            u8::from(self.aux_kb_enabled),
            u8::from(self.fx_enabled),
            u8::from(self.pedal_tap),
            u8::from(self.pedal_layer_scene),
        ]
    }

    /// Reads the settings from an 820-byte program payload.
    pub fn read(payload: &[u8]) -> Result<Self, CbinError> {
        let mut r = BitReader::new(payload);
        let mut v = [0u8; 6];
        for (value, (bit, width)) in v.iter_mut().zip(FIELDS) {
            r.set_bit_pos(bit)?;
            *value = r.read_bits(width)? as u8;
        }
        Ok(Self {
            layer_scene_ii: v[0] == 1,
            aux_kb_curve: v[1],
            aux_kb_enabled: v[2] == 1,
            fx_enabled: v[3] == 1,
            pedal_tap: v[4] == 1,
            pedal_layer_scene: v[5] == 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_field_has_its_own_bits() {
        for (i, (bit, width)) in FIELDS.into_iter().enumerate() {
            let mut payload = vec![0u8; 820];
            let low = bit + width - 1;
            payload[low / 8] |= 0x80 >> (low % 8);
            let got = PanelProgram::read(&payload).unwrap().values();
            assert_eq!(got, std::array::from_fn(|k| u8::from(k == i)), "field {i}");
        }
        assert!(PanelProgram::read(&[0u8; 30]).is_err());
    }

    #[test]
    fn defaults_are_the_firmware_edit_table_defaults() {
        let csv = include_str!("../../../../docs/research/arm-edit-params.csv");
        let names = [
            "LayerScene_private",
            "AuxKbdVelCurve",
            "AuxKbdEnable",
            "FxEnable",
            "PdlTapEnable",
            "PdlLayerSceneEnable",
        ];
        for (name, value) in names.into_iter().zip(PanelProgram::default().values()) {
            let id = format!("Edt_Com_k{name}");
            let row = csv
                .lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .find(|c| c.len() > 6 && c[3] == id)
                .unwrap();
            assert_eq!(row[6].parse(), Ok(value), "{id}");
        }
    }
}
