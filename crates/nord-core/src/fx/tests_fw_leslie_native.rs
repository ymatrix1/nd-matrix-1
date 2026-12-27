//! Recorded state fingerprints of the Leslie processor, and its direct address table.
//!
//! VERIFIED: every expected value was recorded from the tagged instruction by instruction port
//! (checked against the oracle, `tests_fw_leslie_golden`) before that port was removed: the same
//! inputs, folded over the whole machine after every call (every register with its kind,
//! pointer, flag and memory word) and every output word.
//!
//! Check: `every_ring_and_drive_word_stays_as_recorded`, `close_mic_states_stay_as_recorded`.

use super::fw_ext40::{Fp, E40};
use super::fw_leslie_core::{Core, V};
use super::fw_leslie_ring::RingAdvance;

pub(super) fn rows(n: usize, seed: u32) -> Vec<[f32; 4]> {
    let mut s = seed;
    let mut next = move || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((s >> 8) as f32 / 16_777_216.0 - 0.5) * 1.6
    };
    (0..n).map(|_| [next(), next(), next(), next()]).collect()
}

/// FNV-1a over 64 bit words.
pub(super) fn fold(h: u64, w: u64) -> u64 {
    (h ^ w).wrapping_mul(0x0000_0100_0000_01b3)
}

pub(super) const SEED: u64 = 0xcbf2_9ce4_8422_2325;

/// The whole machine state folded into `h`.
pub(super) fn state<F: Fp>(mut h: u64, c: &Core<F>) -> u64 {
    for v in c.rg.iter().flatten() {
        h = match *v {
            V::W(w) => fold(h, u64::from(w)),
            V::F(f) => fold(fold(h, 1), f.to_f64().to_bits()),
        };
    }
    for &w in c.i.iter().chain(&c.m).chain(&c.l).chain(&c.b) {
        h = fold(h, u64::from(w));
    }
    for &f in c.an.iter().chain(&c.az).chain(&c.tf) {
        h = fold(h, u64::from(f));
    }
    for &w in &c.mem {
        h = fold(h, u64::from(w));
    }
    h
}

/// `calls` calls of a machine set up by `set`, folded.
fn run<F: Fp>(calls: usize, seed: u32, set: impl Fn(&mut Core<F>)) -> u64 {
    let mut c = Core::<F>::new();
    set(&mut c);
    let mut h = SEED;
    for row in rows(calls, seed) {
        for x in c.call(row) {
            h = fold(h, u64::from(x.to_bits()));
        }
        h = state(h, &c);
    }
    h
}

fn speeds<F: Fp>(words: [u32; 3], ring: RingAdvance, drive: u32) -> impl Fn(&mut Core<F>) {
    move |c| {
        c.set_speed_words(words);
        c.set_ring(ring);
        if drive != 0 {
            c.set_drive_words(drive);
        }
    }
}

#[test]
fn single_precision_states_stay_as_recorded() {
    let a = ring_free::<f32>([0x22b00, 0x26000, 0x15d00]);
    let b = ring_free::<f32>([0x130500 * 3, 0x14CE00, 0x0b3a00]);
    assert_eq!(
        [run(600, 1, a), run(300, 2, b)],
        [0x8332_8b4c_62e0_d44c, 0x50c9_cae3_33e2_ef69]
    );
}

fn ring_free<F: Fp>(words: [u32; 3]) -> impl Fn(&mut Core<F>) {
    speeds(words, RingAdvance::ADVANCE, 0)
}

#[test]
fn every_ring_and_drive_word_stays_as_recorded() {
    let fast = [0x22b00 * 12, 0x26000 * 12, 0x15d00 * 12];
    let got = [
        run(
            200,
            4,
            speeds::<f32>(fast, RingAdvance::PASS_RESET8, 0x3F00_0000),
        ),
        run(
            200,
            4,
            speeds::<f32>(fast, RingAdvance::FROZEN, 0x3F00_0000),
        ),
        run(
            200,
            5,
            speeds::<f32>([0; 3], RingAdvance::ADVANCE, 0x3F80_0000),
        ),
    ];
    assert_eq!(
        got,
        [
            0x3537_07a2_9be2_5354,
            0x8ae9_4f2d_ec76_1d86,
            0x4b05_8b39_f27f_97c6
        ]
    );
}

#[test]
fn close_mic_states_stay_as_recorded() {
    let got = run::<f32>(300, 6, |c| {
        c.set_ring(RingAdvance::ADVANCE);
        c.set_mic_words(1.0f32.to_bits());
    });
    assert_eq!(got, 0xdfb4_fce2_728c_71bc);
}

#[test]
fn forty_bit_states_stay_as_recorded() {
    let set = ring_free::<E40>([0x22b00 * 7, 0x26000 * 5, 0x15d00 * 9]);
    assert_eq!(run(300, 3, set), 0x18e4_813a_6a5b_927b);
}

#[test]
fn the_direct_address_table_reads_and_writes_the_word_of_the_window_scan() {
    // overlapping, adjacent and separated windows: the first window that holds an address wins;
    // `[(11, 1), (10, 2)]` makes the pair at 10 come from the second window only
    for win in [
        vec![(10u32, 6u32), (14, 6), (30, 4), (100, 2)],
        vec![(11, 1), (10, 2)],
        vec![(5, 4), (9, 4), (8, 3)],
    ] {
        let mut base = Core::<f32>::blank(&win);
        for (k, w) in base.mem.iter_mut().enumerate() {
            *w = 0x1000 + k as u32;
        }
        for a in 0..140u32 {
            // reads: the scan slot (`slot` walks the windows, not the table) is the expectation
            let by_scan = |x: u32| base.slot(x).map_or(0, |(s, _)| base.mem[s]);
            assert_eq!(base.rd(a), by_scan(a), "{win:?} word {a}");
            let tagged = base.ld(a).map(|v| v.wd());
            assert_eq!(base.ld_w(a), tagged, "{win:?} pair load {a}");
            // writes: exactly the scan slot changes
            let mut one = base.clone();
            one.wr(a, 0xDEAD);
            let mut expect = base.mem.clone();
            if let Some((s, _)) = base.slot(a) {
                expect[s] = 0xDEAD;
            }
            assert_eq!(one.mem, expect, "{win:?} store {a}");
            // pair stores equal the tagged store
            let (mut x, mut y) = (base.clone(), base.clone());
            x.wr2_w(a, [0xAAAA, 0xBBBB]);
            y.wr2(a, [V::W(0xAAAA), V::W(0xBBBB)]);
            assert_eq!(x.mem, y.mem, "{win:?} pair store {a}");
        }
    }
}

#[test]
fn a_machine_with_too_wide_windows_falls_back_to_the_window_scan() {
    let mut c = Core::<f32>::blank(&[(0, 4), (1 << 25, 4)]);
    c.wr(2, 7);
    c.wr(1 << 25, 9);
    assert_eq!((c.rd(2), c.rd(1 << 25), c.rd(5)), (7, 9, 0));
    assert_eq!(c.ld_w(2), [7, 0]);
}
