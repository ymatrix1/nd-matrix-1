//! Stored layer focus of each section and Layer Scene of a program.
//!
//! Every section block stores a focus before the layer enables of each scene, in the order of the
//! firmware registry (`Edt_{Org,Pno,Syn}Com_kLayerFocus*_I_private`, `LayerEnable*_I`,
//! `LayerFocus*_II`, `LayerEnable*_II`). The firmware copies the field into its section table and,
//! when the focused layer is off, moves the live focus to the lowest layer that is on.
//!
//! Evidence: `docs/research/layer-focus.md`; spec `docs/specs/cbin-and-presets.md`.

use super::bitstream::BitReader;
use super::container::CbinError;
use super::presets::ProgramDecoded;
use serde::{Deserialize, Serialize};

/// `(section payload byte offset, field width, [scene I bit, scene II bit])` for Organ, Piano
/// and Synth.
///
/// VERIFIED: the section table words of 30 recalled factory programs equal these bits
/// (`tools/arm_program_focus.py recall`, `docs/research/layer-focus.md`), 0 mismatches.
pub(super) const FIELDS: [(usize, usize, [usize; 2]); 3] =
    [(45, 1, [8, 11]), (180, 1, [8, 11]), (327, 2, [8, 13])];

/// Stored focus values (0 = layer A), `[scene][section]`: scene I then II; Organ, Piano, Synth.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerFocus(pub [[u8; 3]; 2]);

impl LayerFocus {
    /// Reads the six fields from an 820-byte program payload.
    pub fn read(payload: &[u8]) -> Result<Self, CbinError> {
        let mut out = Self::default();
        for (section, (byte, width, bits)) in FIELDS.into_iter().enumerate() {
            let block = payload.get(byte..).ok_or(CbinError::TooShort {
                actual: payload.len(),
                min: byte + 1,
            })?;
            for (scene, bit) in bits.into_iter().enumerate() {
                let mut r = BitReader::new(block);
                r.set_bit_pos(bit)?;
                out.0[scene][section] = r.read_bits(width)? as u8;
            }
        }
        Ok(out)
    }
}

/// The focus the firmware shows: the stored layer when it is on, else the lowest layer that is on
/// (layer A for a section without one).
///
/// VERIFIED: view refresh `0xC00F8AB4..0xC00F8BE4` of OS v1.66, checked on the recalled views by
/// `tools/arm_program_focus.py check`.
pub fn live_focus(stored: u8, layer_mask: u8) -> usize {
    let mask = if layer_mask == 0 { 1 } else { layer_mask };
    if stored < 8 && mask & (1 << stored) != 0 {
        usize::from(stored)
    } else {
        mask.trailing_zeros() as usize
    }
}

impl ProgramDecoded {
    /// Focused layer (0 = A) of Organ, Piano and Synth in Layer Scene I or II, as the firmware
    /// shows it after a recall.
    pub fn layer_focus(&self, scene_ii: bool) -> [usize; 3] {
        let masks = if scene_ii {
            [
                self.organ.enable_ii_mask,
                self.piano.enable_ii_mask,
                self.synth.enable_ii_mask,
            ]
        } else {
            let bit = |on: bool, i: u8| u8::from(on) << i;
            let (o, p, s) = (&self.organ, &self.piano, &self.synth);
            [
                bit(o.layer_a_enabled, 0) | bit(o.layer_b_enabled, 1),
                bit(p.layer_a.enabled, 0) | bit(p.layer_b.enabled, 1),
                bit(s.layer_a.enabled, 0) | bit(s.layer_b.enabled, 1) | bit(s.layer_c.enabled, 2),
            ]
        };
        let stored = self.global.layer_focus.0[usize::from(scene_ii)];
        std::array::from_fn(|i| live_focus(stored[i], masks[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(payload: &mut [u8], byte: usize, bit: usize, width: usize, v: u8) {
        for i in 0..width {
            let at = byte * 8 + bit + i;
            if v >> (width - 1 - i) & 1 == 1 {
                payload[at / 8] |= 0x80 >> (at % 8);
            }
        }
    }

    #[test]
    fn the_six_fields_are_read_from_their_bits() {
        let mut p = vec![0u8; 820];
        set(&mut p, 45, 8, 1, 1);
        set(&mut p, 180, 11, 1, 1);
        set(&mut p, 327, 8, 2, 2);
        set(&mut p, 327, 13, 2, 1);
        assert_eq!(LayerFocus::read(&p).unwrap().0, [[1, 0, 2], [0, 1, 1]]);
        assert!(LayerFocus::read(&p[..100]).is_err());
    }

    #[test]
    fn a_focus_on_a_layer_that_is_off_moves_to_the_lowest_layer_on() {
        assert_eq!(live_focus(1, 0b011), 1);
        assert_eq!(live_focus(0, 0b011), 0, "stored A wins over a higher layer");
        assert_eq!(live_focus(1, 0b001), 0);
        assert_eq!(live_focus(2, 0b010), 1);
        assert_eq!(live_focus(1, 0), 0, "an empty mask reads as layer A");
        assert_eq!(live_focus(3, 0b111), 0);
    }

    #[test]
    fn a_program_gives_each_scene_its_own_focus() {
        let mut prog = ProgramDecoded::default();
        prog.organ.layer_a_enabled = true;
        prog.organ.layer_b_enabled = true;
        prog.synth.layer_c.enabled = true;
        prog.synth.layer_a.enabled = false;
        prog.organ.enable_ii_mask = 0b01;
        prog.synth.enable_ii_mask = 0b111;
        prog.global.layer_focus = LayerFocus([[1, 1, 0], [1, 0, 2]]);
        assert_eq!(prog.layer_focus(false), [1, 0, 2]);
        assert_eq!(prog.layer_focus(true), [0, 0, 2]);
    }
}
