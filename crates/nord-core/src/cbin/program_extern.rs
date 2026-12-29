//! Extern settings of the three Synth layers (`Edt_Ext_k*`, manual p.46-47, p.63-64), stored in
//! each Synth layer block.
//!
//! Spec: `docs/specs/cbin-and-presets.md` (Synth section), evidence
//! `docs/research/program-recall-fields.md`.

use serde::{Deserialize, Serialize};

use super::bitstream::BitReader;
use super::container::CbinError;
use super::presets::{read_deltas, MorphDeltas};
use super::program_perf::{SYNTH, SYNTH_BLOCKS};

/// `(bit inside the layer block, width)` of the 13 plain fields, in [`ExternProgram::values`]
/// order: enable, velocity curve, Mod Wheel, Aftertouch, Control Pedal, Swell Pedal, CC number 1,
/// Send On Load, bank LSB, bank MSB, program, Volume Pedal, CC number 2.
/// VERIFIED: the firmware recall of a patched program holds the value written at each, for all
/// three layers, `python tools/arm_program_fields.py`.
pub(super) const FIELDS: [(usize, usize); 13] = [
    (88, 1),
    (89, 2),
    (91, 1),
    (92, 1),
    (93, 1),
    (94, 1),
    (95, 7),
    (102, 1),
    (103, 8),
    (111, 8),
    (119, 7),
    (126, 1),
    (127, 7),
];

/// Block bit of CC VAL 1 and CC VAL 2: a 7-bit value and three 8-bit morph deltas.
/// VERIFIED: base and the three deltas of both, as [`FIELDS`], `python tools/arm_program_fields.py`.
pub(super) const CC_VALUE_BITS: [usize; 2] = [308, 339];

/// One layer's Extern settings as stored.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExternProgram {
    /// The layer is an Extern layer.
    pub enabled: bool,
    /// Keyboard Velocity: Soft, Mid, Hard.
    pub velocity: u8,
    /// Device MIDI switches.
    pub mod_wheel: bool,
    pub aftertouch: bool,
    pub control_pedal: bool,
    pub swell_pedal: bool,
    pub volume_pedal: bool,
    /// Stored CC numbers, `0..=120`.
    pub cc_number: [u8; 2],
    pub send_on_load: bool,
    /// Stored bank words, `0..=128`.
    pub bank_lsb: u8,
    pub bank_msb: u8,
    pub program: u8,
    /// CC VAL 1 and 2 with their morph depths.
    pub cc_value: [u8; 2],
    pub cc_value_morph: [MorphDeltas; 2],
}

impl Default for ExternProgram {
    /// VERIFIED: the firmware defaults of `arm-edit-params.csv`, checked by
    /// `tests::defaults_are_the_firmware_edit_table_defaults`.
    fn default() -> Self {
        Self {
            enabled: false,
            velocity: 1,
            mod_wheel: true,
            aftertouch: true,
            control_pedal: true,
            swell_pedal: true,
            volume_pedal: true,
            cc_number: [3, 3],
            send_on_load: false,
            bank_lsb: 0,
            bank_msb: 0,
            program: 0,
            cc_value: [0, 0],
            cc_value_morph: [MorphDeltas::default(); 2],
        }
    }
}

impl ExternProgram {
    /// The plain fields in [`FIELDS`] order.
    pub(super) fn values(&self) -> [u8; 13] {
        [
            u8::from(self.enabled),
            self.velocity,
            u8::from(self.mod_wheel),
            u8::from(self.aftertouch),
            u8::from(self.control_pedal),
            u8::from(self.swell_pedal),
            self.cc_number[0],
            u8::from(self.send_on_load),
            self.bank_lsb,
            self.bank_msb,
            self.program,
            u8::from(self.volume_pedal),
            self.cc_number[1],
        ]
    }

    /// Reads layers A, B, C from an 820-byte program payload.
    pub fn read_layers(payload: &[u8]) -> Result<[Self; 3], CbinError> {
        let mut out = [Self::default(); 3];
        for (layer, block) in out.iter_mut().zip(SYNTH_BLOCKS) {
            let at = SYNTH * 8 + block;
            let mut r = BitReader::new(payload);
            let mut v = [0u8; 13];
            for (value, (bit, width)) in v.iter_mut().zip(FIELDS) {
                r.set_bit_pos(at + bit)?;
                *value = r.read_bits(width)? as u8;
            }
            let mut cc_value = [0u8; 2];
            let mut cc_value_morph = [MorphDeltas::default(); 2];
            for (i, bit) in CC_VALUE_BITS.into_iter().enumerate() {
                r.set_bit_pos(at + bit)?;
                cc_value[i] = r.read_bits(7)? as u8;
                cc_value_morph[i] = read_deltas(&mut r, 7, 127)?;
            }
            *layer = Self {
                enabled: v[0] == 1,
                velocity: v[1],
                mod_wheel: v[2] == 1,
                aftertouch: v[3] == 1,
                control_pedal: v[4] == 1,
                swell_pedal: v[5] == 1,
                cc_number: [v[6], v[12]],
                send_on_load: v[7] == 1,
                bank_lsb: v[8],
                bank_msb: v[9],
                program: v[10],
                volume_pedal: v[11] == 1,
                cc_value,
                cc_value_morph,
            };
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::bitstream::BitWriter;
    use super::*;

    #[test]
    fn each_layer_reads_its_own_fields() {
        let mut payload = vec![0u8; 820];
        let mut w = BitWriter::new(&mut payload);
        for (l, block) in SYNTH_BLOCKS.into_iter().enumerate() {
            for (i, (bit, width)) in FIELDS.into_iter().enumerate() {
                w.set_bit_pos(SYNTH * 8 + block + bit).unwrap();
                let value = (i + l) as u32 & ((1 << width) - 1);
                w.write_bits(value, width).unwrap();
            }
            w.set_bit_pos(SYNTH * 8 + block + CC_VALUE_BITS[1]).unwrap();
            w.write_bits(60 + l as u32, 7).unwrap();
            w.write_bits(254, 8).unwrap();
        }
        let got = ExternProgram::read_layers(&payload).unwrap();
        for (l, layer) in got.iter().enumerate() {
            let want: [u8; 13] =
                std::array::from_fn(|i| ((i + l) as u32 & ((1 << FIELDS[i].1) - 1)) as u8);
            assert_eq!(layer.values(), want, "layer {l}");
            assert_eq!(layer.cc_value, [0, 60 + l as u8]);
            assert_eq!(layer.cc_value_morph[1].wheel, 1.0);
        }
        assert!(ExternProgram::read_layers(&[0u8; 400]).is_err());
    }

    #[test]
    fn defaults_are_the_firmware_edit_table_defaults() {
        let csv = include_str!("../../../../docs/research/arm-edit-params.csv");
        let names = [
            "Enable",
            "VelCurve",
            "ModWheelEnable",
            "AftertouchEnable",
            "CtrlPedalEnable",
            "SwellPedalEnable",
            "CCNumber1",
            "SendOnLoad",
            "BCValue_LSB",
            "BCValue_MSB",
            "PCValue",
            "VolPedalEnable",
            "CCNumber2",
        ];
        for (name, value) in names.into_iter().zip(ExternProgram::default().values()) {
            let id = format!("Edt_Ext_k{name}");
            let row = csv
                .lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .find(|c| c.len() > 6 && c[3] == id)
                .unwrap();
            assert_eq!(row[6].parse(), Ok(value), "{id}");
        }
    }
}
