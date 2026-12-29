//! The presets a program's sections were loaded from: list position, name hash and layer count
//! (`Edt_Com_k{Org,Pno,Syn}Preset*`), in the global program header. Display data: nothing here
//! changes the sound.
//!
//! Spec: `docs/specs/cbin-and-presets.md` (Global Program Header), evidence
//! `docs/research/program-preset-refs.md`.

use serde::{Deserialize, Serialize};

use super::bitstream::BitReader;
use super::container::CbinError;

/// Payload bit of `Edt_Com_kOrgPresetPos`; the other fields follow in `Buffer_kMultiCom` order.
/// VERIFIED: the name hashes read here equal `nord_name_hash` of a preset of the same backup,
/// checked by `python tools/ns4_preset_refs.py <backup>.ns4b` (Organ 30 of 32, Piano A 63 of 65,
/// Synth A 154 of 175; the others name no preset of the backup).
pub const FIRST_BIT: usize = 50;

/// `(bit, width)` of every field in stored order: organ position and hash; piano position, two
/// hashes, two layer counts; synth position, three hashes, three layer counts.
pub(super) const FIELDS: [(usize, usize); 14] = [
    (50, 10),
    (60, 32),
    (92, 10),
    (102, 32),
    (134, 32),
    (166, 2),
    (168, 2),
    (170, 10),
    (180, 32),
    (212, 32),
    (244, 32),
    (276, 2),
    (278, 2),
    (280, 2),
];

/// The Organ preset.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganPresetRef {
    /// Index in the preset list when the program was stored (`bank * 64 + location`). It can be
    /// stale: presets move, so the name hash is what identifies the preset.
    pub position: u16,
    /// `nord_name_hash` of the preset name, `0` = none.
    pub name_hash: u32,
}

/// The Piano presets of layers A, B.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PianoPresetRef {
    /// Index in the preset list when the program was stored (`bank * 64 + location`). It can be
    /// stale: presets move, so the name hash is what identifies the preset.
    pub position: u16,
    /// `nord_name_hash` of the preset name, `0` = none.
    pub name_hash: [u32; 2],
    /// Layer count of the preset behind each layer (`0` = none).
    pub layer_count: [u8; 2],
}

/// The Synth presets of layers A, B, C.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynthPresetRef {
    /// Index in the preset list when the program was stored (`bank * 64 + location`). It can be
    /// stale: presets move, so the name hash is what identifies the preset.
    pub position: u16,
    /// `nord_name_hash` of the preset name, `0` = none.
    pub name_hash: [u32; 3],
    /// Layer count of the preset behind each layer (`0` = none).
    pub layer_count: [u8; 3],
}

/// The three stored references.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetRefs {
    pub organ: OrganPresetRef,
    pub piano: PianoPresetRef,
    pub synth: SynthPresetRef,
}

impl PresetRefs {
    /// The field values in the order of [`FIELDS`].
    pub(super) fn values(&self) -> [u32; 14] {
        let (o, p, s) = (&self.organ, &self.piano, &self.synth);
        [
            u32::from(o.position),
            o.name_hash,
            u32::from(p.position),
            p.name_hash[0],
            p.name_hash[1],
            u32::from(p.layer_count[0]),
            u32::from(p.layer_count[1]),
            u32::from(s.position),
            s.name_hash[0],
            s.name_hash[1],
            s.name_hash[2],
            u32::from(s.layer_count[0]),
            u32::from(s.layer_count[1]),
            u32::from(s.layer_count[2]),
        ]
    }

    /// Reads the references from an 820-byte program payload.
    pub fn read(payload: &[u8]) -> Result<Self, CbinError> {
        let mut r = BitReader::new(payload);
        let mut v = [0u32; 14];
        for (out, (bit, width)) in v.iter_mut().zip(FIELDS) {
            r.set_bit_pos(bit)?;
            *out = r.read_bits(width)?;
        }
        Ok(Self {
            organ: OrganPresetRef {
                position: v[0] as u16,
                name_hash: v[1],
            },
            piano: PianoPresetRef {
                position: v[2] as u16,
                name_hash: [v[3], v[4]],
                layer_count: [v[5] as u8, v[6] as u8],
            },
            synth: SynthPresetRef {
                position: v[7] as u16,
                name_hash: [v[8], v[9], v[10]],
                layer_count: [v[11] as u8, v[12] as u8, v[13] as u8],
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::bitstream::BitWriter;
    use super::*;

    #[test]
    fn the_fields_are_contiguous_from_bit_50_to_282() {
        let mut at = FIRST_BIT;
        for (bit, width) in FIELDS {
            assert_eq!(bit, at);
            at += width;
        }
        assert_eq!(at, 282, "two obsolete bits, then SectionEnable at 284");
    }

    #[test]
    fn each_field_is_read_from_its_own_bits() {
        let mut payload = vec![0u8; 820];
        let mut w = BitWriter::new(&mut payload);
        for (i, (bit, width)) in FIELDS.into_iter().enumerate() {
            w.set_bit_pos(bit).unwrap();
            w.write_bits(i as u32 % 3 + 1, width).unwrap();
        }
        let refs = PresetRefs::read(&payload).unwrap();
        assert_eq!(refs.values(), std::array::from_fn(|i| i as u32 % 3 + 1));
    }

    #[test]
    fn a_short_payload_is_an_error() {
        assert!(PresetRefs::read(&[0u8; 20]).is_err());
    }
}
