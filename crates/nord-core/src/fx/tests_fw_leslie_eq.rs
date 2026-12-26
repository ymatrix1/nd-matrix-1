//! The cabinet equations against the typed steps they replace: the whole machine, after the same
//! run from the same state.
//!
//! VERIFIED: registers with their tags, pointers, flags and every memory word are equal, for the
//! two boot contexts and for other tap and section counts, single precision and 40 bit.

use super::fw_ext40::{Fp, E40};
use super::fw_leslie_core::Core;

/// The state pointer words of the two cabinet contexts and their signal blocks.
const CONTEXTS: [(u32, u32); 2] = [(0xB2F2A, 0xB4850), (0xB2F2C, 0xB4C7C)];

fn state<F: Fp>(c: &Core<F>) -> String {
    format!(
        "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
        c.rg, c.i, c.m, c.l, c.b, c.an, c.az, c.tf, c.mem
    )
}

fn compare<F: Fp>(taps: Option<u32>, sections: Option<u32>) {
    let mut typed = Core::<F>::new();
    for k in 0..300 {
        let x = 0.3 * (k as f32 * 0.31).sin();
        typed.call([x, 0.5 * x, -x, 0.1]);
    }
    let mut eq = typed.clone();
    for round in 0..40 {
        let (pointer, block) = CONTEXTS[round % 2];
        for c in [&mut typed, &mut eq] {
            let st = c.rd(pointer);
            if let Some(v) = taps {
                c.wr(st.wrapping_sub(23), v);
            }
            if let Some(v) = sections {
                c.wr(st.wrapping_sub(29), v);
            }
            for k in 0..4 {
                let v = 0.2 * ((round * 4 + k) as f32 * 0.7).sin();
                c.wr(block + k as u32, v.to_bits());
            }
            (c.i[0], c.i[1]) = (block, st);
            (c.m[0], c.m[2], c.m[9]) = (0, 2, 1);
        }
        typed.typed_callee();
        eq.cabinet();
        assert!(
            state(&typed) == state(&eq),
            "round {round}, taps {taps:?}, sections {sections:?}"
        );
    }
}

#[test]
fn the_cabinet_equations_keep_the_state_of_the_typed_steps() {
    compare::<f32>(None, None);
    compare::<E40>(None, None);
}

#[test]
fn they_keep_it_for_other_tap_and_section_counts() {
    // the words hold the count plus one
    for (taps, sections) in [(1, 2), (2, 3), (8, 5), (65, 2)] {
        compare::<f32>(Some(taps), Some(sections));
    }
    compare::<E40>(Some(4), Some(4));
}
