//! Per Program output bus of each source (`Edt_Com_kAudioRoutingBus*`, manual p.59), in the global
//! program header. Heard only with Output Routing Mode set to Per Program.
//!
//! Spec: `docs/specs/cbin-and-presets.md` (Global Program Header), evidence
//! `docs/research/program-recall-fields.md`.

use serde::{Deserialize, Serialize};

use super::bitstream::BitReader;
use super::container::CbinError;

/// Number of sources: Organ, Rotary, Piano A, Piano B, Synth A, Synth B, Synth C (the order of
/// `engine::output_routing`).
pub const SOURCES: usize = 7;

/// `(bit, width)` of each source's bus, in [`SOURCES`] order.
/// VERIFIED: the firmware recall of a patched program holds the value written at these bits for
/// all seven, `python tools/arm_program_fields.py` (`docs/research/program-recall-fields.md`).
pub(super) const FIELDS: [(usize, usize); SOURCES] = [
    (294, 2),
    (296, 3),
    (299, 2),
    (301, 3),
    (304, 2),
    (306, 3),
    (309, 3),
];

/// Stored values: `0..=3` = Main, Sub I, Sub II, Sub III; Piano B, Synth B and C also `4` (follow
/// the layer to the left); the Rotary also `4` and `5`, its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramBuses(pub [u8; SOURCES]);

impl Default for ProgramBuses {
    /// VERIFIED: the firmware defaults of `arm-edit-params.csv`, checked by
    /// `tests::defaults_are_the_firmware_edit_table_defaults`.
    fn default() -> Self {
        Self([0, 5, 0, 4, 0, 4, 4])
    }
}

impl ProgramBuses {
    /// Reads the seven fields from an 820-byte program payload.
    pub fn read(payload: &[u8]) -> Result<Self, CbinError> {
        let mut r = BitReader::new(payload);
        let mut out = [0u8; SOURCES];
        for (value, (bit, width)) in out.iter_mut().zip(FIELDS) {
            r.set_bit_pos(bit)?;
            *value = r.read_bits(width)? as u8;
        }
        Ok(Self(out))
    }
}

#[cfg(test)]
mod tests {
    use super::super::bitstream::BitWriter;
    use super::*;

    #[test]
    fn the_fields_are_contiguous_from_294_to_312() {
        let mut at = 294;
        for (bit, width) in FIELDS {
            assert_eq!(bit, at);
            at += width;
        }
        assert_eq!(at, 312);
    }

    #[test]
    fn each_source_is_read_from_its_own_bits() {
        let want = [1, 2, 3, 1, 2, 3, 4];
        let mut payload = vec![0u8; 820];
        let mut w = BitWriter::new(&mut payload);
        for ((bit, width), value) in FIELDS.into_iter().zip(want) {
            w.set_bit_pos(bit).unwrap();
            w.write_bits(value, width).unwrap();
        }
        let got = ProgramBuses::read(&payload).unwrap().0;
        assert_eq!(got.map(u32::from), want);
        assert!(ProgramBuses::read(&[0u8; 30]).is_err());
    }

    #[test]
    fn a_bus_wider_than_its_field_does_not_encode() {
        let mut p = crate::cbin::ProgramDecoded::default();
        p.global.audio_bus = Some(ProgramBuses([9, 5, 0, 4, 0, 4, 4]));
        assert!(p.to_cbin_file(0, 0).is_err());
    }

    #[test]
    fn defaults_are_the_firmware_edit_table_defaults() {
        let csv = include_str!("../../../../docs/research/arm-edit-params.csv");
        let names = ["Org", "Leslie", "PnoA", "PnoB", "SynA", "SynB", "SynC"];
        for (name, value) in names.into_iter().zip(ProgramBuses::default().0) {
            let id = format!("Edt_Com_kAudioRoutingBus{name}");
            let row = csv
                .lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .find(|c| c.len() > 6 && c[3] == id)
                .unwrap();
            assert_eq!(row[6].parse(), Ok(value), "{id}");
        }
    }
}
