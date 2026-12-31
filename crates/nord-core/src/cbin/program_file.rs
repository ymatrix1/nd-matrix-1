//! Header-preserving encoders for `.ns4p` / `.ns4l` program files.
//!
//! `ProgramDecoded::to_cbin_file` rebuilds the header from scratch (reserved bytes zero). Stored
//! programs written back over an existing file must keep the original 48-byte header, so this
//! module encodes against a template. Spec: `docs/specs/cbin-and-presets.md` (Program write-back).

use super::bitstream::{merge_fields, record_fields, Fields};
use super::container::{CbinError, CbinFile, CbinKind};
use super::presets::ProgramDecoded;

impl ProgramDecoded {
    /// Encodes against `template`, keeping its header (format version, kind, bank, location,
    /// category and the 18 reserved bytes). The checksum is kept when the payload is unchanged,
    /// so an unedited program re-encodes to the identical file.
    pub fn to_cbin_file_like(&self, template: &CbinFile) -> Result<CbinFile, CbinError> {
        self.encode_like(template, &Self::from_cbin_file(template)?)
    }

    /// [`Self::to_cbin_file_like`] with `base`, the program `self` was edited from: only what
    /// differs between their encodings is written over the template.
    pub(super) fn encode_like(
        &self,
        template: &CbinFile,
        base: &Self,
    ) -> Result<CbinFile, CbinError> {
        let mut file =
            self.to_cbin_file(template.header.bank_index, template.header.location_index)?;
        let mut header = template.header.clone();
        header.category_id = self.category_id;
        // An unchanged payload keeps the template checksum (byte-identical file); an edited one
        // gets the CRC-32 of `cbin/checksum.rs` (VERIFIED on the factory backup).
        // The decoders collapse some raw values (OQ31): merge per field, so a field changes only
        // where the encoding of `self` differs from the encoding of the program decoded from the
        // template (AGENTS.md rule 5; same rule as `SectionPreset::to_file_like`).
        // Checked by `tests::factory_headers_checksums_and_preset_blocks_are_as_documented`
        // (factory bank).
        let (base, fields) = base.payload_with_fields()?;
        let (new, _) = self.payload_with_fields()?;
        if base.len() == template.payload.len() && new.len() == base.len() {
            let mut merged = template.payload.clone();
            merge_fields(&mut merged, &base, &new, &fields);
            file.payload = merged;
        }
        let unchanged = file.payload == template.payload;
        file.header = header;
        if !unchanged {
            file.refresh_checksum();
        }
        Ok(file)
    }

    /// The payload of [`Self::to_cbin_file`] with the position of every field in it.
    fn payload_with_fields(&self) -> Result<(Vec<u8>, Fields), CbinError> {
        let mut payload = Vec::new();
        let mut fields = Vec::new();
        for (block, written) in [
            record_fields(|| self.global.pack())?,
            record_fields(|| self.organ.pack())?,
            record_fields(|| self.piano.pack())?,
            record_fields(|| self.synth.pack())?,
        ] {
            let start = payload.len() * 8;
            fields.extend(written.into_iter().map(|(at, width)| (start + at, width)));
            payload.extend(block);
        }
        // The zone codes sit inside the layer blocks; `to_cbin_file` writes them after the packs.
        let (payload, zones) = record_fields(|| {
            let mut out = payload.clone();
            super::kb_zone::write_codes(&mut out, &self.global.kb_zone)?;
            Ok(out)
        })?;
        fields.extend(zones);
        // The stored switches sit inside the sections too.
        let (payload, switches) = record_fields(|| {
            let mut out = payload.clone();
            self.put_stored_switches(&mut out, super::program_switches::put_always)?;
            Ok(out)
        })?;
        fields.extend(switches);
        Ok((payload, fields))
    }

    /// Encodes as a Live slot file (`.ns4l`). VERIFIED: all 8 `Live/Bank 1/Live 0..7.ns4l`
    /// entries in Factory Restore RevK v1.66 are 868 bytes, `schema_le = 0x0139`, payload[0]
    /// `0x2C`, with `bank_index = 0` (`0x0C`) and `location_index = slot` (`0x0E`), max err 0;
    /// checked by `tools/verify_engine_cbin_w20_provenance.py`.
    pub fn to_live_cbin_file(&self, slot: u16) -> Result<CbinFile, CbinError> {
        let mut file = self.to_cbin_file(0, slot)?;
        file.header.kind = CbinKind::Live;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_template_is_byte_identical_when_unedited_and_updates_checksum_when_edited() {
        let prog = ProgramDecoded::default();
        let mut template = prog.to_cbin_file(3, 17).unwrap();
        template.header.reserved = [7u8; 18];
        template.header.checksum = 0xDEAD_BEEF; // pretend hardware value
        let bytes = template.to_bytes();
        let parsed = CbinFile::parse(&bytes).unwrap();
        let decoded = ProgramDecoded::from_cbin_file(&parsed).unwrap();
        assert_eq!(
            decoded.to_cbin_file_like(&parsed).unwrap().to_bytes(),
            bytes
        );

        let mut edited = decoded;
        edited.global.tempo_bpm = 97.0;
        let out = edited.to_cbin_file_like(&parsed).unwrap();
        assert_eq!(out.header.reserved, [7u8; 18]);
        assert_eq!(out.header.bank_index, 3);
        assert!(out.checksum_ok());
        assert_ne!(out.header.checksum, 0xDEAD_BEEF);
        let back =
            ProgramDecoded::from_cbin_file(&CbinFile::parse(&out.to_bytes()).unwrap()).unwrap();
        assert_eq!(back.global.tempo_bpm, 97.0);
    }

    #[test]
    fn bits_the_decoder_collapses_survive_an_edit() {
        let blank = ProgramDecoded::default().to_cbin_file(1, 2).unwrap();
        // Find a payload bit that decode + pack does not return (OQ31: an unknown raw value).
        let lossy = (0..blank.payload.len() * 8).find_map(|bit| {
            let mut t = blank.clone();
            t.payload[bit / 8] ^= 0x80 >> (bit % 8);
            let back = ProgramDecoded::from_cbin_file(&t).ok()?;
            let again = back.to_cbin_file(1, 2).ok()?;
            (again.payload != t.payload).then_some((bit, t))
        });
        let (bit, mut template) = lossy.expect("the program decoder collapses some bit");
        template.refresh_checksum();
        let decoded = ProgramDecoded::from_cbin_file(&template).unwrap();
        let same = decoded.to_cbin_file_like(&template).unwrap();
        assert_eq!(same.to_bytes(), template.to_bytes(), "unedited, bit {bit}");
        let mut edited = decoded;
        edited.global.tempo_bpm = 99.0;
        let out = edited.to_cbin_file_like(&template).unwrap();
        let kept = out.payload[bit / 8] & (0x80 >> (bit % 8));
        assert_eq!(kept, template.payload[bit / 8] & (0x80 >> (bit % 8)));
        assert_ne!(out.payload, template.payload);
        assert!(out.checksum_ok());
    }

    #[test]
    fn live_file_has_live_kind_and_decodes_like_a_program() {
        let file = ProgramDecoded::default().to_live_cbin_file(5).unwrap();
        let parsed = CbinFile::parse(&file.to_bytes()).unwrap();
        assert_eq!(parsed.header.kind, CbinKind::Live);
        assert_eq!(parsed.header.location_index, 5);
        assert_eq!(
            ProgramDecoded::from_cbin_file(&parsed)
                .unwrap()
                .global
                .tempo_bpm,
            120.0
        );
    }

    /// Payload bits that differ between two programs that differ only in `edit`.
    fn bits_of(edit: impl Fn(&mut ProgramDecoded)) -> Vec<usize> {
        let a = ProgramDecoded::default().to_cbin_file(0, 0).unwrap();
        let mut prog = ProgramDecoded::default();
        edit(&mut prog);
        let b = prog.to_cbin_file(0, 0).unwrap();
        (0..a.payload.len() * 8)
            .filter(|i| (a.payload[i / 8] ^ b.payload[i / 8]) & (0x80 >> (i % 8)) != 0)
            .collect()
    }

    #[test]
    fn an_edit_of_a_collapsed_raw_value_writes_the_whole_field() {
        use crate::morph::CrossfadeWidth;
        let large = bits_of(|p| p.global.split_crossfades[0] = CrossfadeWidth::Large);
        assert_eq!(large.len(), 1);
        let mut template = ProgramDecoded::default().to_cbin_file(0, 0).unwrap();
        // raw 3 decodes as Large, like raw 2
        for i in [large[0], large[0] + 1] {
            template.payload[i / 8] |= 0x80 >> (i % 8);
        }
        let mut prog = ProgramDecoded::from_cbin_file(&template).unwrap();
        assert_eq!(prog.global.split_crossfades[0], CrossfadeWidth::Large);
        prog.global.split_crossfades[0] = CrossfadeWidth::Off;
        let out = prog.to_cbin_file_like(&template).unwrap();
        let back = ProgramDecoded::from_cbin_file(&out).unwrap();
        assert_eq!(back.global.split_crossfades[0], CrossfadeWidth::Off);
    }

    #[test]
    fn an_edit_of_a_collapsed_value_in_a_program_fx_block_writes_the_whole_field() {
        let mut template = ProgramDecoded::default().to_cbin_file(0, 0).unwrap();
        // organ FX block: payload byte 45 (organ) + 80, EQ Treble raw 63 at its bit 144
        let first = (45 + 80) * 8 + 144;
        for (n, bit) in (first..first + 7).enumerate() {
            let mask = 0x80u8 >> (bit % 8);
            template.payload[bit / 8] &= !mask;
            if n > 0 {
                template.payload[bit / 8] |= mask;
            }
        }
        let mut prog = ProgramDecoded::from_cbin_file(&template).unwrap();
        assert!(prog.organ.fx.eq_treble_db > 15.0);
        prog.organ.fx.eq_treble_db = 0.0;
        let out = prog.to_cbin_file_like(&template).unwrap();
        let back = ProgramDecoded::from_cbin_file(&out).unwrap();
        assert_eq!(back.organ.fx.eq_treble_db, 0.0);
    }
}
