//! `ReverbMulti::set_signed_bounds`: the port with the SHARC+ compare against the oracle run with
//! the rules of the chip (`python tools/fx_rvbmulti.py golden <core2_sram.bin> --sharc-plus`,
//! 3,600 and 30,000 calls), and the silent-call skip under it.

use super::fw_ext40::E40;
use super::fw_rvbm::{FwReverbMultiF32, ReverbMulti};
use super::tests_fw_rvbm_golden::{fnv, run_with};
use super::tests_fw_rvbm_golden_data::Golden;

const SHORT: &str = include_str!("../../../../docs/research/data/fx-rvbmulti-golden-sharcplus.csv");
const LONG: &str =
    include_str!("../../../../docs/research/data/fx-rvbmulti-golden-sharcplus-long.csv");

fn rows(csv: &str) -> Vec<Golden> {
    csv.lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let f: Vec<&str> = line.trim().split(',').collect();
            Golden {
                rvb_type: f[0].parse().unwrap(),
                noise: f[1] == "noise",
                amount: f[2].parse().unwrap(),
                calls: f[3].parse().unwrap(),
                hash: u64::from_str_radix(&f[4][2..], 16).unwrap(),
                nonzero: f[5].parse().unwrap(),
                first: f[6].parse().unwrap(),
            }
        })
        .collect()
}

fn check(csv: &str) {
    let rows = rows(csv);
    assert_eq!(rows.len(), 20);
    for g in &rows {
        let out = run_with::<E40>(g, g.calls, true);
        let flat = || out.iter().flatten().copied();
        let tag = format!("type {} noise {} calls {}", g.rvb_type, g.noise, g.calls);
        assert_eq!(
            flat().filter(|w| w & 0x7FFF_FFFF != 0).count(),
            g.nonzero,
            "{tag}"
        );
        assert_eq!(fnv(flat()), g.hash, "{tag}: hash of every output word");
    }
}

#[test]
fn the_signed_port_reproduces_the_oracle_with_the_rules_of_the_chip() {
    check(SHORT);
}

#[test]
fn the_signed_port_equals_that_oracle_over_the_whole_tail() {
    check(LONG);
}

#[test]
fn the_skip_of_silent_calls_changes_nothing_under_the_signed_bounds() {
    for t in ReverbMulti::<f32>::TYPES {
        let make = || {
            let mut r = FwReverbMultiF32::new(t).unwrap();
            r.set_signed_bounds(true);
            r.set_amount(127.0, true);
            r
        };
        let (mut skip, mut full) = (make(), make());
        full.never_skip();
        for k in 0..2_000_usize {
            let mut a = [[0.0f32; 2]; 4];
            if (1_500..1_504).contains(&k) {
                a = [[0.25, -0.25]; 4];
            }
            let mut b = a;
            skip.process_block4(&mut a);
            full.process_block4(&mut b);
            assert_eq!(
                a.map(|f| f.map(f32::to_bits)),
                b.map(|f| f.map(f32::to_bits)),
                "type {t} call {k}"
            );
        }
    }
}

#[test]
fn switching_the_bounds_back_restores_the_default_rule() {
    let mut r = FwReverbMultiF32::new(2).unwrap();
    let mut off = FwReverbMultiF32::new(2).unwrap();
    r.set_signed_bounds(true);
    r.set_signed_bounds(false);
    for k in 0..3_000_usize {
        let mut a = [[if k == 0 { 1.0f32 } else { 0.0 }; 2]; 4];
        let mut b = a;
        r.process_block4(&mut a);
        off.process_block4(&mut b);
        assert_eq!(a, b, "call {k}");
    }
}

/// Output words of `calls` calls of seeded noise under one bounds rule and word set.
fn noise_hash(rvb_type: usize, color: usize, ring: bool, signed: bool, calls: usize) -> u64 {
    let mut r = FwReverbMultiF32::new(rvb_type).expect("a captured type");
    r.set_ring_words(ring);
    r.set_color(color);
    r.set_signed_bounds(signed);
    let mut s = 0x2545_F491u32;
    let mut words = Vec::with_capacity(calls * 8);
    for _ in 0..calls {
        let mut f = [[0.0f32; 2]; 4];
        for v in f.iter_mut().flatten() {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            *v = ((s >> 8) as f32 - 8_388_608.0) / 33_554_432.0;
        }
        r.process_block4(&mut f);
        words.extend(f.iter().flatten().map(|v| v.to_bits()));
    }
    fnv(words)
}

/// With the words the firmware sends (`set_ring_words`, the default) no tap steps out of the
/// line, so the compare rule cannot matter. With the captured words it does.
#[test]
fn the_bounds_rule_is_inert_under_the_firmware_words() {
    // the captured words first diverge within this many calls
    const CALLS: usize = 14_000;
    for rvb_type in FwReverbMultiF32::TYPES {
        for color in 0..3 {
            assert_eq!(
                noise_hash(rvb_type, color, true, false, CALLS),
                noise_hash(rvb_type, color, true, true, CALLS),
                "type {rvb_type} colour {color}"
            );
        }
        assert_ne!(
            noise_hash(rvb_type, 0, false, false, CALLS),
            noise_hash(rvb_type, 0, false, true, CALLS),
            "control, captured words: type {rvb_type}"
        );
    }
}
