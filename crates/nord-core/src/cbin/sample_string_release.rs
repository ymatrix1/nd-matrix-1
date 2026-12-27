//! The "special release behaviour" block of a String sample's `\0sty` chunk (OS v1.30).
//!
//! Library 4.2 records carry 16 extra bytes at `+92`. With `+94` non-zero and `+95 == 1` the
//! firmware parser fills three curves at `+96..+104`, each through three keys (interleaved: curve
//! `j` is bytes `96 + j`, `99 + j`, `102 + j`). Played by `synth/string_release.rs`
//! (opt-in `--sample-string-release`), see
//! [sample-string-release](../../../../docs/research/sample-string-release.md).
//!
//! VERIFIED (run of the ARM sample loader, OS v1.66, one byte changed per run on the Spitfire
//! String Quintet 4.2 sample; `tools/sty_string_release.py parse`): the offsets of the three
//! curves, and that the block is off unless `+94 != 0` and `+95 == 1`.

use serde::{Deserialize, Serialize};

/// Byte that must be non-zero.
const PRESENT: usize = 94;
/// Byte that must be 1.
const ENABLE: usize = 95;
/// First byte of the interleaved curve table.
const CURVES: usize = 96;
/// Chunk length that holds the whole table.
const END: usize = CURVES + 9;

/// The three key curves of a String sample's special release, raw bytes `0..=127`, each as the
/// values at the low, middle and high anchor key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringRelease {
    /// How far the level drops (bytes `96, 99, 102`).
    pub level: [u8; 3],
    /// How fast it drops (bytes `97, 100, 103`).
    pub rate: [u8; 3],
    /// Release knob per key (bytes `98, 101, 104`); replaces bytes `79..=81`.
    pub release: [u8; 3],
}

impl StringRelease {
    /// Decodes the block of a `\0sty` payload, `None` when the record has none.
    pub fn parse(payload: &[u8]) -> Option<Self> {
        if payload.len() < END || payload[PRESENT] == 0 || payload[ENABLE] != 1 {
            return None;
        }
        let curve = |j: usize| [0, 1, 2].map(|k| payload[CURVES + 3 * k + j].min(127));
        Some(Self {
            level: curve(0),
            rate: curve(1),
            release: curve(2),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk() -> Vec<u8> {
        let mut c = vec![0; 108];
        c[94] = 1;
        c[95] = 1;
        for (i, b) in c[96..105].iter_mut().enumerate() {
            *b = 10 + i as u8; // synthetic
        }
        c
    }

    #[test]
    fn the_curves_are_interleaved() {
        let r = StringRelease::parse(&chunk()).unwrap();
        assert_eq!(r.level, [10, 13, 16]);
        assert_eq!(r.rate, [11, 14, 17]);
        assert_eq!(r.release, [12, 15, 18]);
    }

    #[test]
    fn both_gate_bytes_and_the_length_are_needed() {
        for (at, value) in [(94, 0), (95, 0), (95, 2)] {
            let mut c = chunk();
            c[at] = value;
            assert_eq!(StringRelease::parse(&c), None, "byte {at} = {value}");
        }
        let mut c = chunk();
        c[94] = 2;
        assert!(StringRelease::parse(&c).is_some());
        assert_eq!(StringRelease::parse(&chunk()[..104]), None);
        assert_eq!(StringRelease::parse(&[0; 92]), None);
    }
}
