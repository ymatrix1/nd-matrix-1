//! Per-layer keyboard zone code (`Edt_Org_kKbZone`, `Edt_Pno_kKbZone`, `Edt_Syn_kKbZone`) of a program.
//!
//! The code is a 4-bit field at the start of every layer block, right before the octave shift:
//! Organ / Piano layers `+8`, Synth layers `+58` (block-relative bits). The enumeration has 12
//! values (`0..=11`, firmware default 5, `docs/research/arm-edit-params.csv`). What a value means is
//! decoded in [`crate::engine`]'s routing module; this file only reads and writes the bits, so a
//! program encoded with the codes it was decoded from is bit identical.
//!
//! Spec: `docs/specs/cbin-and-presets.md` (layer blocks), `docs/specs/morph-and-zones.md` (zones).

use super::bitstream::{BitReader, BitWriter};
use super::container::CbinError;

/// Number of layers in dispatcher order: Organ A, B, Piano A, B, Synth A, B, C.
pub const LAYER_COUNT: usize = 7;

/// Firmware default of `Edt_*_kKbZone` (VERIFIED: `arm-edit-params.csv`, 234 of 384 factory organ A layers store it).
/// Checked by `tests::default_codes_are_the_firmware_default`.
pub const DEFAULT_CODE: u8 = 5;

/// `(program payload byte offset of the section, bit offset of the layer block, bit offset of the field in the block)`.
///
/// VERIFIED (Synth `+58`, order/width/neighbour): OS v1.66 `bank0_CODE.bin` `Buffer_kSynLay`
/// packs `Edt_Syn_kKbZone` (`+58`, 4b) immediately before `Edt_Syn_kOctaveShift` (`+62`, 4b),
/// checked by `tools/ns4_fw_order_check.py` (16 fields, 0 problems) and
/// `tests::synth_kb_zone_precedes_recalled_octave`; `octave` `+62` is verified 9/9 in
/// `docs/research/data/synth-file-fields-recall.csv` (`tools/arm_program_synth_fields.py`),
/// max err 0. EMPIRICAL (Organ and Piano `+8`): edit ids `0x161`/`0x162`, `0x14D`/`0x14E` in
/// `arm-edit-params.csv`; 384 factory programs hold only codes `0..=10` there.
pub(super) const FIELDS: [(usize, usize, usize); LAYER_COUNT] = [
    (45, 144, 8),
    (45, 392, 8),
    (180, 104, 8),
    (180, 200, 8),
    (327, 248, 58),
    (327, 656, 58),
    (327, 1064, 58),
];

/// Serde default and `Default` value: all seven layers at the firmware default code.
pub fn default_codes() -> [u8; LAYER_COUNT] {
    [DEFAULT_CODE; LAYER_COUNT]
}

/// Reads the seven layer codes from a 820-byte program payload.
pub fn read_codes(payload: &[u8]) -> Result<[u8; LAYER_COUNT], CbinError> {
    let mut out = default_codes();
    for (code, (section, block, field)) in out.iter_mut().zip(FIELDS) {
        let tail = payload.get(section..).ok_or(CbinError::TooShort {
            actual: payload.len(),
            min: section + 1,
        })?;
        let mut r = BitReader::new(tail);
        r.set_bit_pos(block + field)?;
        *code = r.read_bits(4)? as u8;
    }
    Ok(out)
}

/// Writes the seven layer codes into a 820-byte program payload (the inverse of [`read_codes`]).
pub fn write_codes(payload: &mut [u8], codes: &[u8; LAYER_COUNT]) -> Result<(), CbinError> {
    for (code, (section, block, field)) in codes.iter().zip(FIELDS) {
        let mut w = BitWriter::new(payload);
        w.set_bit_pos(section * 8 + block + field)?;
        w.write_bits(u32::from(code & 0x0F), 4)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(buf: &mut [u8], bit: usize, value: u8) {
        for i in 0..4 {
            let b = (value >> (3 - i)) & 1;
            let pos = bit + i;
            let mask = 0x80u8 >> (pos % 8);
            if b == 1 {
                buf[pos / 8] |= mask;
            } else {
                buf[pos / 8] &= !mask;
            }
        }
    }

    #[test]
    fn default_codes_are_the_firmware_default() {
        assert_eq!(default_codes(), [5; 7]);
        let csv = include_str!("../../../../docs/research/arm-edit-params.csv");
        let default = |name: &str| -> u8 {
            csv.lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .find(|c| c.len() > 6 && c[3] == name)
                .unwrap_or_else(|| panic!("{name}"))[6]
                .parse()
                .unwrap()
        };
        for name in ["Edt_Org_kKbZone", "Edt_Pno_kKbZone", "Edt_Syn_kKbZone"] {
            assert_eq!(default(name), DEFAULT_CODE, "{name}");
        }
    }

    #[test]
    fn written_codes_read_back_and_leave_the_other_bits() {
        let mut p = vec![0xFFu8; 820];
        let codes = [0, 1, 2, 3, 4, 5, 10];
        write_codes(&mut p, &codes).unwrap();
        assert_eq!(read_codes(&p).unwrap(), codes);
        let mut same = p.clone();
        write_codes(&mut same, &codes).unwrap();
        assert_eq!(same, p);
        // 7 fields of 4 bits: nothing else moved
        let cleared: u32 = p.iter().map(|b| b.count_zeros()).sum();
        let want: u32 = codes.iter().map(|c| 4 - c.count_ones()).sum();
        assert_eq!(cleared, want);
    }

    #[test]
    fn codes_are_read_from_the_layer_blocks() {
        let mut payload = vec![0u8; 820];
        for (i, (section, block, field)) in FIELDS.iter().enumerate() {
            put(&mut payload[*section..], block + field, i as u8 + 1);
        }
        assert_eq!(read_codes(&payload).unwrap(), [1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn program_decode_carries_the_codes_and_pack_keeps_the_bits() {
        use crate::cbin::{CbinFile, ProgramDecoded};
        let cbin = ProgramDecoded::default().to_cbin_file(0, 0).unwrap();
        let mut payload = cbin.payload.clone();
        for (i, (section, block, field)) in FIELDS.iter().enumerate() {
            put(
                &mut payload[*section..],
                block + field,
                [0, 6, 4, 9, 1, 2, 3][i],
            );
        }
        let patched = CbinFile {
            header: cbin.header,
            payload,
        };
        let prog = ProgramDecoded::from_cbin_file(&patched).unwrap();
        assert_eq!(prog.global.kb_zone, [0, 6, 4, 9, 1, 2, 3]);
        // the decoded program re-packs with its stored bits (raw payload preserved)
        let again = prog.to_cbin_file(0, 0).unwrap();
        assert_eq!(read_codes(&again.payload).unwrap(), [0, 6, 4, 9, 1, 2, 3]);
    }

    #[test]
    fn short_payload_is_an_error() {
        assert!(read_codes(&[0u8; 10]).is_err());
    }

    #[test]
    fn synth_kb_zone_precedes_recalled_octave() {
        // Buffer_kSynLay: Edt_Syn_kKbZone (+58, 4b) immediately before Edt_Syn_kOctaveShift (+62, 4b).
        for &(section, block, field) in &FIELDS[4..] {
            assert_eq!(section, 327);
            assert_eq!(field, 58);
            assert_eq!(field + 4, 62);
            assert!(matches!(block, 248 | 656 | 1064));
        }
        let recall = include_str!("../../../../docs/research/data/synth-file-fields-recall.csv");
        let rows: Vec<&str> = recall
            .lines()
            .filter(|l| l.split(',').nth(2) == Some("octave"))
            .collect();
        assert_eq!(rows.len(), 9);
        assert!(rows.iter().all(|r| r.ends_with(",1")), "{rows:?}");
    }
}
