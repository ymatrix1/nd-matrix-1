//! Firmware parity of the 2-frame routine `0x12435C` of the reverb of types 0 and 1 (Spring, the
//! piano units): the port against the `sharc-fx` oracle, 3000 calls per case, on the first 4 of the
//! 8 input words of the 4-frame cases (`tests_fw_rvb_golden.rs`).
//!
//! VERIFIED: hashes, counts and first calls are derived numbers from
//! `python tools/fx_rvbcore_golden.py SRAM/core2_sram.bin --piano`.

use super::fw_ext40::E40;
use super::fw_reverb::Reverb;

/// The same seed as `tests_fw_rvb_golden_data.rs`.
use super::tests_fw_rvb_golden_data::{CALLS, SEED};

/// `(type, colour, send, dry, noise, hash, non-zero words, first call with output)`.
type Golden = (usize, usize, u32, u32, bool, u64, usize, usize);

#[rustfmt::skip]
const GOLDEN: [Golden; 8] = [
    (0, 0, 0x3f800000, 0x00000000, false, 0xe371c5f1c83f3a7c, 6660, 1335),
    (0, 0, 0x3ec00000, 0x3f6d517e, true, 0xfb1908cbe1b65659, 12000, 0),
    (1, 0, 0x3f800000, 0x00000000, false, 0xd0374f5cd9638897, 6668, 1333),
    (1, 0, 0x3ec00000, 0x3f6d517e, true, 0x07810b4ec9e94739, 12000, 0),
    (0, 1, 0x3f800000, 0x00000000, true, 0xff9aee72e7b21d18, 6660, 1335),
    (0, 2, 0x3f800000, 0x00000000, true, 0x741fb7055934dfdc, 6660, 1335),
    (1, 1, 0x3f800000, 0x00000000, true, 0x1129547835ca7b67, 6668, 1333),
    (1, 2, 0x3f800000, 0x00000000, true, 0x5425adccbc3bb5ae, 6668, 1333),
];

fn fnv(words: &[u32]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for b in words.iter().flat_map(|w| w.to_le_bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3);
    }
    h
}

#[test]
fn the_spring_piano_routine_reproduces_the_oracle_fingerprints() {
    for (rvb_type, colour, send, dry, noise, hash, nonzero, first) in GOLDEN {
        let mut r = Reverb::<E40>::new(rvb_type);
        r.set_color(colour);
        r.set_amount_words(f32::from_bits(send), f32::from_bits(dry), true);
        let mut s = SEED;
        let mut words = Vec::new();
        let mut live = None;
        for k in 0..CALLS {
            // 8 words per call are drawn, as for the 4-frame routine; the first 4 are used
            let mut f = [[0.0f32; 2]; 4];
            for (i, v) in f.iter_mut().flatten().enumerate() {
                *v = if noise {
                    s ^= s << 13;
                    s ^= s >> 17;
                    s ^= s << 5;
                    ((s >> 8) as f32 - 8_388_608.0) / 33_554_432.0
                } else {
                    f32::from(k == 0 && i < 2)
                };
            }
            let mut two = [f[0], f[1]];
            r.process_block2(&mut two);
            // the sign of a zero is not compared (the oracle prints `-0` for a flushed underflow)
            let w = two.as_flattened().iter().map(|v| v.to_bits());
            let w: Vec<u32> = w
                .map(|w| if w & 0x7FFF_FFFF == 0 { 0 } else { w })
                .collect();
            if live.is_none() && w.iter().any(|&w| w != 0) {
                live = Some(k);
            }
            words.extend(w);
        }
        let tag = format!("type {rvb_type} colour {colour} noise {noise}");
        assert_eq!(words.iter().filter(|&&w| w != 0).count(), nonzero, "{tag}");
        assert_eq!(live.unwrap_or(0), first, "{tag}: first call with output");
        assert_eq!(fnv(&words), hash, "{tag}: hash of every output word");
    }
}
