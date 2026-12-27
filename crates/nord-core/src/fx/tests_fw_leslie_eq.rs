//! The cabinet equations and the processor under random words, as recorded fingerprints.
//!
//! VERIFIED: every expected value was recorded from the core cabinet steps and the tagged port
//! (checked against the oracle) before they were removed, over the whole machine after each run
//! or call: two boot contexts, other tap and section counts, random rotor words (both clamp
//! branches) and random coefficients with loud input, single precision and 40 bit.
//!
//! Check: `the_cabinet_stays_as_recorded`, `it_stays_as_recorded_for_other_tap_and_section_counts`.

use super::fw_ext40::{Fp, E40};
use super::fw_leslie_core::Core;
use super::tests_fw_leslie_native::{fold, state, SEED};

/// A test signal in -1 to 1 from integers only: `sin` differs in the last bit between the math
/// libraries of the platforms, and the recorded values must not.
fn wave(k: usize, step: usize) -> f32 {
    (k * step % 64) as f32 / 32.0 - 1.0
}

/// The state pointer words of the two cabinet contexts and their signal blocks.
const CONTEXTS: [(u32, u32); 2] = [(0xB2F2A, 0xB4850), (0xB2F2C, 0xB4C7C)];

fn cabinet_runs<F: Fp>(taps: Option<u32>, sections: Option<u32>) -> u64 {
    let mut core = Core::<F>::new();
    let mut h = SEED;
    for k in 0..300 {
        let x = 0.3 * wave(k, 3);
        core.call([x, 0.5 * x, -x, 0.1]);
    }
    for round in 0..40 {
        let (pointer, block) = CONTEXTS[round % 2];
        {
            let c = &mut core;
            let st = c.rd(pointer);
            if let Some(v) = taps {
                c.wr(st.wrapping_sub(23), v);
            }
            if let Some(v) = sections {
                c.wr(st.wrapping_sub(29), v);
            }
            for k in 0..4 {
                let v = 0.2 * wave(round * 4 + k, 7);
                c.wr(block + k as u32, v.to_bits());
            }
            (c.i[0], c.i[1]) = (block, st);
            (c.m[0], c.m[2], c.m[9]) = (0, 2, 1);
        }
        core.cabinet();
        h = state(h, &core);
    }
    h
}

#[test]
fn the_cabinet_stays_as_recorded() {
    let got = [
        cabinet_runs::<f32>(None, None),
        cabinet_runs::<E40>(None, None),
    ];
    assert_eq!(got, [0x6f3a_6223_942a_681a, 0xf4c0_1645_fab3_5e7b]);
}

#[test]
fn it_stays_as_recorded_for_other_tap_and_section_counts() {
    // the words hold the count plus one
    let got = [
        cabinet_runs::<f32>(Some(1), Some(2)),
        cabinet_runs::<f32>(Some(2), Some(3)),
        cabinet_runs::<f32>(Some(8), Some(5)),
        cabinet_runs::<f32>(Some(65), Some(2)),
        cabinet_runs::<E40>(Some(4), Some(4)),
    ];
    assert_eq!(
        got,
        [
            0x3a74_f758_3cae_779b,
            0xd948_056a_cdf5_4e4f,
            0x12b7_e278_0813_9e1f,
            0x3d9b_ce14_dfb6_f229,
            0x97f0_56a3_a373_3ca5
        ]
    );
}

/// Random words for everything the rotor equations read (phase, limit and gate words, depth,
/// counter and delay coefficients), so both clamp branches and non zero smoothing run.
fn scramble_rotor<F: Fp>(c: &mut Core<F>, seed: &mut u32) {
    let mut next = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *seed
    };
    for a in [0xB2F21, 0xB2F23, 0xB2F25, 0xB2F27] {
        for k in 0..2 {
            let w = next();
            c.wr(a + k, w);
        }
    }
    for k in 0..2 {
        let gate = next() >> 30;
        c.wr(0xB2F1F + k, gate);
    }
    let (i0, i1) = (c.rd(0xB4CB4), c.rd(0xB4CB5));
    for a in (38..42)
        .map(|k| i0 + k)
        .chain([11, 12, 7, 9, 6].map(|k| i1 - k))
    {
        let v = (next() >> 16) as f32 / 4_096.0 - 8.0;
        c.wr(a, v.to_bits());
    }
    for a in (32..36).map(|k| i0 + k).chain([i1 - 13]) {
        let w = next() >> 8;
        c.wr(a, w);
    }
}

fn rotor_runs<F: Fp>() -> u64 {
    let mut c = Core::<F>::new();
    let (mut seed, mut h) = (41, SEED);
    for k in 0..400 {
        scramble_rotor(&mut c, &mut seed);
        let x = 0.1 * wave(k, 3);
        for y in c.call([x; 4]) {
            h = fold(h, u64::from(y.to_bits()));
        }
        h = state(h, &c);
    }
    h
}

#[test]
fn random_rotor_words_stay_as_recorded() {
    assert_eq!(
        [rotor_runs::<f32>(), rotor_runs::<E40>()],
        [0xe031_b75d_b7e5_86bd, 0x5e87_ddf3_4fdd_0f6b]
    );
}

/// Replaces every word that holds an ordinary float (coefficients, gains, limits, filter states,
/// fractions) with a random one. Pointers, lengths and counters are small integers and stay.
fn scramble_floats<F: Fp>(c: &mut Core<F>, seed: &mut u32) {
    for (base, len, off) in c.win {
        for k in 0..len {
            let w = c.mem[(off + k) as usize];
            let exponent = (w >> 23) & 0xFF;
            if (64..=140).contains(&exponent) {
                *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = (*seed >> 8) as f32 / 16_777_216.0 * 1.8 - 0.9;
                c.wr(base + k, v.to_bits());
            }
        }
    }
}

fn coefficient_runs<F: Fp>(loud: f32) -> u64 {
    let mut c = Core::<F>::new();
    let (mut seed, mut h) = (7, SEED);
    let mut x = 0x1234_5678u32;
    for k in 0..600 {
        if k % 25 == 0 {
            scramble_floats(&mut c, &mut seed);
        }
        let row = [0; 4].map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((x >> 8) as f32 / 16_777_216.0 - 0.5) * loud
        });
        for y in c.call(row) {
            h = fold(h, u64::from(y.to_bits()));
        }
        h = state(h, &c);
    }
    h
}

#[test]
fn random_coefficients_and_loud_input_stay_as_recorded() {
    let got = [
        coefficient_runs::<f32>(1.6),
        coefficient_runs::<f32>(40.0),
        coefficient_runs::<E40>(12.0),
    ];
    assert_eq!(
        got,
        [
            0x83bf_a247_a02d_c035,
            0xb70f_d076_c306_6269,
            0x67f6_caf8_3716_823c
        ]
    );
}
