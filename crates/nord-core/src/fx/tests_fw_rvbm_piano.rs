//! Firmware parity of the 2-frame routine `0x1211C1` of the multi-tap reverb: the port against
//! the `sharc-fx` oracle on every type, 3600 calls of an impulse at `kRvbAmt` 127 and of noise
//! at 63 (the first 4 of the 8 input words of the 4-frame cases, `tests_fw_rvbm_golden.rs`).
//!
//! VERIFIED: hashes, counts and first calls are derived numbers from
//! `python tools/fx_rvbmulti.py golden-piano SRAM/core2_sram.bin --calls 3600`.

use super::fw_ext40::E40;
use super::fw_rvbm::ReverbMulti;
use super::tests_fw_rvbm_golden::{fnv, Input, SEED};

/// VERIFIED: the captured `kRvbAmt` words `(send, dry)` of 127 and 63, as in
/// `tests_fw_rvbm_golden.rs`, checked by `the_piano_routine_reproduces_the_oracle_fingerprints`.
const AMT_127: (u32, u32) = (0x3F80_0000, 0);
const AMT_63: (u32, u32) = (0x3EBB_0410, 0x3F6E_4FB0);

/// `(type, noise, hash, non-zero words, first call with output)`.
type Golden = (usize, bool, u64, usize, usize);

#[rustfmt::skip]
const GOLDEN: [Golden; 20] = [
    (2, false, 0x4861_bf64_6b20_c071, 8852, 848),
    (2, true, 0xc61b_0ff0_6b3a_730f, 14400, 0),
    (3, false, 0x34c4_e485_b0bf_ec05, 4636, 1912),
    (3, true, 0xafe9_49fc_932f_39b1, 14400, 0),
    (4, false, 0x8efc_880f_4918_bcd3, 7153, 1061),
    (4, true, 0x51dd_1d7b_645a_72cb, 14400, 0),
    (5, false, 0xe8f1_4b74_ca27_f7e5, 1738, 2557),
    (5, true, 0x0649_949b_066f_4dac, 14400, 0),
    (6, false, 0x182e_b7ba_5c42_7a50, 6596, 1219),
    (6, true, 0x4ee3_eb39_8f53_35a6, 14400, 0),
    (7, false, 0xe67b_7c5e_3ade_7c1c, 6602, 1219),
    (7, true, 0x2bfc_d132_783d_259b, 14400, 0),
    (8, false, 0xa01e_76e6_fa8c_4284, 2586, 2157),
    (8, true, 0x0a25_c330_de5b_93c0, 14400, 0),
    (9, false, 0xebe3_545b_a9e5_e898, 2594, 2157),
    (9, true, 0x0079_e135_c76d_abc4, 14400, 0),
    (10, false, 0x9d5b_0eaf_6628_bdce, 884, 3025),
    (10, true, 0x52d7_d3c9_514f_6a5c, 14400, 0),
    (11, false, 0x8d22_f132_c718_a734, 884, 3025),
    (11, true, 0xbf33_af41_8447_cbae, 14400, 0),
];

#[test]
fn the_piano_routine_reproduces_the_oracle_fingerprints() {
    for (rvb_type, noise, hash, nonzero, first) in GOLDEN {
        let mut r = ReverbMulti::<E40>::new(rvb_type).expect("a captured type");
        let (send, dry) = if noise { AMT_63 } else { AMT_127 };
        r.set_amount_words(f32::from_bits(send), f32::from_bits(dry), true);
        let mut input = Input { noise, s: SEED };
        let mut words = Vec::new();
        let mut live = None;
        for k in 0..3600 {
            let f = input.next(k);
            let mut two = [f[0], f[1]];
            r.process_block2(&mut two);
            let w = two.as_flattened().iter().map(|v| v.to_bits()).map(|w| {
                if w & 0x7FFF_FFFF == 0 {
                    0
                } else {
                    w
                }
            });
            let before = words.len();
            words.extend(w);
            if live.is_none() && words[before..].iter().any(|&w| w != 0) {
                live = Some(k);
            }
        }
        let tag = format!("type {rvb_type} noise {noise}");
        assert_eq!(words.iter().filter(|&&w| w != 0).count(), nonzero, "{tag}");
        assert_eq!(live, Some(first), "{tag}: first call with output");
        assert_eq!(fnv(words), hash, "{tag}: hash of every output word");
    }
}
