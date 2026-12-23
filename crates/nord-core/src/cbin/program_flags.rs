//! GLOBAL effect flags of a program (`Edt_Com_kEffects{Cmp,Dly,Rvb}Global`, ids `0x1A9`, `0x1AD`,
//! `0x1B9`): 1 bit each in the global program header (payload byte 0, the `0x2C` block).
//!
//! Spec: `docs/specs/cbin-and-presets.md` (Global Program Header), evidence
//! `docs/research/program-globals.md`.

use serde::{Deserialize, Serialize};

use super::bitstream::{BitReader, BitWriter};
use super::container::CbinError;

/// Payload bit of the Compressor GLOBAL flag; Delay follows at `+1`, Reverb at `+2`.
/// EMPIRICAL (bits 47 and 48): position = the `Buffer_kMultiCom` field order of `bank0_CODE.bin`
/// packed with the stored widths of `arm-edit-params.csv` from bit 8 (it reproduces the split,
/// transpose, tempo and section enable positions already decoded), corroborated by the factory
/// programs (`docs/research/program-globals.md` s3). The firmware recall does not read them.
pub const FIRST_BIT: usize = 47;

/// Payload bit of the Reverb GLOBAL flag.
/// VERIFIED: the firmware's recall of 122 factory programs holds the value read here,
/// `tools/arm_program_globals.py` (`docs/research/data/program-globals-recall.json`).
pub const REVERB_BIT: usize = FIRST_BIT + 2;

/// The GLOBAL modes a program stores. GROUP modes are not stored (they copy settings to the layers).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlobalFxFlags {
    pub compressor: bool,
    pub delay: bool,
    pub reverb: bool,
}

impl GlobalFxFlags {
    /// Reads the three flags from an 820-byte program payload.
    pub fn read(payload: &[u8]) -> Result<Self, CbinError> {
        let mut r = BitReader::new(payload);
        r.set_bit_pos(FIRST_BIT)?;
        Ok(Self {
            compressor: r.read_bool()?,
            delay: r.read_bool()?,
            reverb: r.read_bool()?,
        })
    }

    /// Writes the three flags (the rest of the header is left alone).
    pub fn write(&self, w: &mut BitWriter) -> Result<(), CbinError> {
        w.set_bit_pos(FIRST_BIT)?;
        w.write_bool(self.compressor)?;
        w.write_bool(self.delay)?;
        w.write_bool(self.reverb)
    }

    /// `true` when any GLOBAL mode is on.
    pub fn any(&self) -> bool {
        self.compressor || self.delay || self.reverb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_flag_has_its_own_bit() {
        for (i, want) in [
            (47, [true, false, false]),
            (48, [false, true, false]),
            (REVERB_BIT, [false, false, true]),
        ] {
            let mut payload = vec![0u8; 820];
            payload[i / 8] |= 0x80 >> (i % 8);
            let f = GlobalFxFlags::read(&payload).unwrap();
            assert_eq!([f.compressor, f.delay, f.reverb], want, "bit {i}");
            assert!(f.any());
        }
    }

    #[test]
    fn neighbouring_bits_are_not_read() {
        let mut payload = vec![0u8; 820];
        for i in [45, 46, 50, 51] {
            payload[i / 8] |= 0x80 >> (i % 8);
        }
        assert!(!GlobalFxFlags::read(&payload).unwrap().any());
    }

    #[test]
    fn write_then_read_is_the_identity_and_keeps_the_other_bits() {
        let mut buf = vec![0xFFu8; 45];
        let f = GlobalFxFlags {
            compressor: false,
            delay: true,
            reverb: false,
        };
        f.write(&mut BitWriter::new(&mut buf)).unwrap();
        assert_eq!(GlobalFxFlags::read(&buf).unwrap(), f);
        assert_eq!(buf[5], 0b1111_1110, "bit 47 cleared only");
        assert_eq!(buf[6], 0b1011_1111, "bit 49 cleared only");
        assert!(buf[..5].iter().chain(&buf[7..]).all(|&b| b == 0xFF));
    }

    #[test]
    fn a_short_payload_is_an_error() {
        assert!(GlobalFxFlags::read(&[0u8; 5]).is_err());
    }
}
