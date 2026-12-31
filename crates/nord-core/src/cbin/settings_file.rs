//! `Settings.ns4t`: the global settings of the instrument (`Edt_Sys_*`), the System, Sound and
//! Output menus, pedals and MIDI. This decodes the settings the engine honours; the whole layout
//! is in `tools/ns4_settings.py`.
//!
//! The payload is block tag `0x42` and then the fields of the firmware's `Buffer_kSysCom` list,
//! packed with the stored widths of `arm-edit-params.csv` from bit 8. VERIFIED: the factory
//! settings file holds the firmware default in 27 of its 29 fields with a nonzero default, checked
//! by `python tools/ns4_settings.py --check <backup>.ns4b` (`docs/research/settings-file.md`).
//!
//! Spec: `docs/specs/cbin-and-presets.md` (Settings).

use serde::{Deserialize, Serialize};

use super::bitstream::BitReader;
use super::container::{CbinError, CbinFile, CbinKind};

/// Payload length of a `.ns4t`. VERIFIED: the factory settings file is 124 bytes, 48 of header,
/// checked by `tests::other_layouts_are_refused` and `python tools/ns4_settings.py`.
const PAYLOAD_LEN: usize = 76;
/// First payload byte. VERIFIED: `Settings/Bank 1/Settings.ns4t` payload byte 0 in Factory
/// Restore RevK v1.66 (file offset 48, 124 bytes total); checked by
/// `tools/verify_engine_cbin_w20_provenance.py` and `python tools/ns4_settings.py`.
const BLOCK_TAG: u8 = 0x42;
/// Header schema of the layout read here. VERIFIED: `schema_le` at offset `0x14` of
/// `Settings/Bank 1/Settings.ns4t` in Factory Restore RevK v1.66; checked by
/// `tools/verify_engine_cbin_w20_provenance.py` and `python tools/preset_check.py <backup>.ns4b`.
const SCHEMA: u16 = 0x6C;

/// The decoded settings, stored values (the menu choice indices; levels in their own units).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsDecoded {
    /// B3 Organ Keyboard Trig Point: `false` High, `true` Low.
    pub organ_trigger_low: bool,
    /// Global Transpose in semitones, `-6..=6`.
    pub transpose: i8,
    /// Fine Tune in cents, `-50..=50`.
    pub fine_tune_cents: i8,
    /// Piano Pedal Noise level in dB, `-6..=6`.
    pub piano_pedal_noise_db: i8,
    /// Piano String Res level in dB, `-6..=6`.
    pub piano_string_res_db: i8,
    /// B3 Tonewheel Mode: Clean, Vintage 1, Vintage 2.
    pub tonewheel_mode: u8,
    /// B3 Click Level: Normal, High.
    pub organ_click_high: bool,
    /// Rotary Bass/Horn balance, `0..=4` (70/30 .. 30/70).
    pub rotary_balance: u8,
    /// Low, Normal, High.
    pub horn_speed: u8,
    pub horn_acc: u8,
    pub rotor_speed: u8,
    pub rotor_acc: u8,
    /// Output Routing Mode: `false` Global, `true` Per Program.
    pub per_program_routing: bool,
    /// Output choice of the Main, Sub I, II, III buses, `0..=6`.
    pub bus_outputs: [u8; 4],
    /// Global mode output per source (Organ, Rotary, Piano A, B, Synth A, B, C).
    pub global_out: [u8; 7],
}

impl SettingsDecoded {
    /// Decodes a `.ns4t`.
    pub fn from_cbin_file(file: &CbinFile) -> Result<Self, CbinError> {
        if file.header.kind != CbinKind::Settings {
            return Err(CbinError::UnknownTag(file.header.kind.tag()));
        }
        if file.payload.len() < PAYLOAD_LEN {
            return Err(CbinError::TooShort {
                actual: file.payload.len(),
                min: PAYLOAD_LEN,
            });
        }
        // another layout of the same size would be applied as garbage
        if file.header.schema_id != SCHEMA || file.payload[0] != BLOCK_TAG {
            return Err(CbinError::BitstreamError(format!(
                "unknown settings layout (schema {:#06x}, tag {:#04x})",
                file.header.schema_id, file.payload[0]
            )));
        }
        let mut r = BitReader::new(&file.payload);
        let mut bits = |at: usize, width: usize| -> Result<u8, CbinError> {
            r.set_bit_pos(at)?;
            Ok(r.read_bits(width)? as u8)
        };
        // A raw value above the maximum is a negative number in two's complement. EMPIRICAL: the
        // rule of the program Transpose (`program_transpose`); the factory file holds zeros.
        let signed = |raw: u8, width: u32, max: i16| -> i8 {
            let raw = i16::from(raw);
            (if raw > max { raw - (1 << width) } else { raw }) as i8
        };
        let transpose = signed(bits(15, 4)?, 4, 6);
        let fine_tune_cents = signed(bits(19, 8)?, 8, 50);
        let mut bus_outputs = [0; 4];
        for (i, out) in bus_outputs.iter_mut().enumerate() {
            *out = bits(27 + 3 * i, 3)?;
        }
        let mut global_out = [0; 7];
        for (i, out) in global_out.iter_mut().enumerate() {
            *out = bits(209 + 4 * i, 4)?;
        }
        // The bit offsets here and above are those of the layout in the module docs (VERIFIED
        // there, `python tools/ns4_settings.py --check`).
        Ok(Self {
            // EMPIRICAL: the firmware default is 1 and the manual's default (p.58) is High.
            organ_trigger_low: bits(168, 1)? == 0,
            transpose,
            fine_tune_cents,
            piano_pedal_noise_db: signed(bits(156, 4)?, 4, 6),
            piano_string_res_db: signed(bits(160, 4)?, 4, 6),
            tonewheel_mode: bits(164, 2)?,
            organ_click_high: bits(191, 1)? == 1,
            rotary_balance: bits(185, 3)?,
            horn_speed: bits(176, 2)?,
            horn_acc: bits(178, 2)?,
            rotor_speed: bits(180, 2)?,
            rotor_acc: bits(182, 2)?,
            per_program_routing: bits(208, 1)? == 1,
            bus_outputs,
            global_out,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::bitstream::BitWriter;
    use super::super::container::CbinHeader;
    use super::*;

    fn file(fields: &[(usize, usize, u32)]) -> CbinFile {
        let mut payload = vec![0u8; PAYLOAD_LEN];
        payload[0] = 0x42;
        let mut w = BitWriter::new(&mut payload);
        for &(at, width, value) in fields {
            w.set_bit_pos(at).unwrap();
            w.write_bits(value, width).unwrap();
        }
        CbinFile {
            header: CbinHeader {
                format_version: 1,
                kind: CbinKind::Settings,
                bank_index: 0,
                location_index: 0,
                category_id: 0,
                schema_id: 0x6C,
                schema_le: 0x6C,
                checksum: 0,
                reserved: [0; 18],
            },
            payload,
        }
    }

    #[test]
    fn each_field_is_read_from_its_own_bits() {
        let got = SettingsDecoded::from_cbin_file(&file(&[
            (168, 1, 0),  // Low
            (15, 4, 10),  // -6
            (19, 8, 206), // -50
            (27, 3, 1),
            (36, 3, 6),
            (156, 4, 6),
            (160, 4, 12), // -4
            (164, 2, 2),
            (176, 2, 0),
            (178, 2, 1),
            (180, 2, 2),
            (182, 2, 1),
            (185, 3, 4),
            (191, 1, 1),
            (208, 1, 1),
            (209, 4, 1),
            (233, 4, 7),
        ]))
        .unwrap();
        assert_eq!(
            got,
            SettingsDecoded {
                organ_trigger_low: true,
                transpose: -6,
                fine_tune_cents: -50,
                piano_pedal_noise_db: 6,
                piano_string_res_db: -4,
                tonewheel_mode: 2,
                organ_click_high: true,
                rotary_balance: 4,
                horn_speed: 0,
                horn_acc: 1,
                rotor_speed: 2,
                rotor_acc: 1,
                per_program_routing: true,
                bus_outputs: [1, 0, 0, 6],
                global_out: [1, 0, 0, 0, 0, 0, 7],
            }
        );
    }

    #[test]
    fn other_layouts_are_refused() {
        assert_eq!(file(&[]).payload.len() + 48, 124);
        let mut f = file(&[]);
        f.header.schema_id = 0x6D;
        assert!(SettingsDecoded::from_cbin_file(&f).is_err());
        let mut f = file(&[]);
        f.payload[0] = 0;
        assert!(SettingsDecoded::from_cbin_file(&f).is_err());
    }

    #[test]
    fn other_kinds_and_short_payloads_are_errors() {
        let mut f = file(&[]);
        f.header.kind = CbinKind::Program;
        assert!(SettingsDecoded::from_cbin_file(&f).is_err());
        let mut f = file(&[]);
        f.payload.truncate(20);
        assert!(SettingsDecoded::from_cbin_file(&f).is_err());
    }
}
