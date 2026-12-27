//! Pinned results of the native Bass and B3 routines on synthetic machines.
//!
//! The interpreter comparisons need the OS update file, so CI does not run them. These hashes
//! catch a change of any word the routines write without it.
//!
//! VERIFIED: the values were recorded from the routines before the move to the host FPU
//! (`main` at `2ee2f4a0c`), which the interpreter comparisons check on the real image.
//! Check: `the_bass_and_b3_routines_write_the_pinned_words`.

use super::super::Machine;
use super::tests::{dm_hash, next, seeded};
use super::*;

type Call = fn(&mut Machine);

/// [`seeded`] with the pointer words of the processors aimed at separate filled regions, so the
/// delay lines, the lattices and the weight tables are walked (random pointers would read 0).
/// The layout is ours; only the offsets from `i11` and `i2` are the routines'.
fn wired(seed: u64) -> Machine {
    let mut m = seeded(seed);
    // small magnitudes (2^-17 to 2^-4, two words in five zero) keep the filters finite
    let mut s = seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1;
    for (at, n) in [
        (0x9_5100, 0x500),
        (0xB_3000, 0x3B8),
        (0xB_4000, 0x1000),
        (0xC_0200, 0x200),
    ] {
        for k in 0..n {
            let r = next(&mut s);
            let small = (((r >> 8) & 1) as u32) << 31
                | (110 + ((r >> 12) % 13) as u32) << 23
                | (r >> 24) as u32 & 0x7F_FFFF;
            m.wr(at + k, if r % 5 < 2 { 0 } else { small });
        }
    }
    let (i2, i3, i10, i11) = (0xB_4100_u32, 0xB_4200, 0xB_4300, 0xB_4480);
    for (k, v) in [i2, i3, i10, i11].into_iter().enumerate() {
        m.wr(0xB_470C + k as u32, v);
    }
    // the eight table offsets of the lattice state sum
    for k in 0..=8 {
        m.wr(i2 + 16 + k, 2 * k);
    }
    // the two delay lines: state words, buffer, index (twice), lattice states and coefficients
    for (off, buffer, state, lattice) in [
        (-32_i32, 0xB_4600_u32, 0xB_4680_u32, 0xB_4880_u32),
        (-24, 0xB_4640, 0xB_4690, 0xB_4900),
    ] {
        let a = i11.wrapping_add_signed(off);
        for (k, v) in [
            (0, state),
            (1, state + 8),
            (2, buffer),
            (4, buffer),
            (5, buffer),
            (6, lattice),
            (7, lattice + 0x40),
        ] {
            m.wr(a + k, v);
        }
    }
    // lattice states and coefficients of the eight sections, and the `i7` block of the B3
    m.wr(i11 - 16, 0xB_4780);
    m.wr(i11 - 15, 0xB_4800);
    m.wr(i11 - 14, 0xB_4500);
    m
}

/// Window hash after `CALLS` calls of the generator and one processor, chained over `SEEDS`.
fn run(processor: Call, fast: bool) -> u64 {
    const SEEDS: u64 = 16;
    const CALLS: usize = 12;
    (1..=SEEDS).fold(0, |h, seed| {
        let mut m = wired(seed);
        m.native_fast = fast;
        for _ in 0..CALLS {
            gen(&mut m);
            processor(&mut m);
        }
        // a NaN made by the host FPU differs between platforms, so none may get in
        assert!(
            m.mem.iter().all(|w| w & 0x7FFF_FFFF <= 0x7F80_0000) || !fast,
            "seed {seed}: NaN in the fast window"
        );
        h.rotate_left(7) ^ dm_hash(&m)
    })
}

#[test]
fn the_bass_and_b3_routines_write_the_pinned_words() {
    let got = [
        run(proc, false),
        run(proc, true),
        run(proc_b3, false),
        run(proc_b3, true),
    ];
    println!("PIN {got:#x?}");
    assert_eq!(got, PINNED, "Bass exact, Bass fast, B3 exact, B3 fast");
}

const PINNED: [u64; 4] = [
    0x0438_ab41_a12b_bdf0,
    0x8602_46c1_4c11_03c7,
    0x941c_593a_a8e1_1e97,
    0x6213_d385_17fb_70a4,
];
