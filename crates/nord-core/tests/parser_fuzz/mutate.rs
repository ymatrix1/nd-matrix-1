//! Seeded mutations and the case runner.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// xorshift64*, so a failing case is reproduced by its seed on every platform.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Words that sit on the edges of the length, count and offset fields.
const EDGES: [u32; 8] = [
    0,
    1,
    0x7F,
    0xFFFF,
    0x8000,
    0x7FFF_FFFF,
    0x8000_0000,
    u32::MAX,
];

/// One to eight edits of `seed`: bit flips, edge words in both byte orders, truncation,
/// growth, and copies of one span over another.
pub fn mutate(seed: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut d = seed.to_vec();
    for _ in 0..1 + rng.below(8) {
        if d.is_empty() {
            break;
        }
        let at = rng.below(d.len());
        match rng.below(8) {
            0 => d[at] ^= 1 << rng.below(8),
            1 => d[at] = rng.next() as u8,
            2 | 3 => {
                let v = EDGES[rng.below(EDGES.len())];
                let word = if rng.below(2) == 0 {
                    v.to_be_bytes()
                } else {
                    v.to_le_bytes()
                };
                let n = (1 + rng.below(4)).min(d.len() - at);
                let from = if word[0] == 0 { 4 - n } else { 0 };
                d[at..at + n].copy_from_slice(&word[from..from + n]);
            }
            4 => d.truncate(at),
            5 => d.extend((0..rng.below(64)).map(|_| rng.next() as u8)),
            6 => {
                let from = rng.below(d.len());
                let n = (1 + rng.below(64)).min(d.len() - at.max(from));
                d.copy_within(from..from + n, at);
            }
            _ => {
                let n = (1 + rng.below(64)).min(d.len() - at);
                d[at..at + n].fill(if rng.below(2) == 0 { 0 } else { 0xFF });
            }
        }
    }
    d
}

pub fn iterations(default: u64) -> u64 {
    std::env::var("NS4_FUZZ_ITERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Runs `target` on each fixture and on `iters` mutations of it.
pub fn fuzz(name: &str, fixtures: &[Vec<u8>], iters: u64, target: impl Fn(&[u8])) {
    for (f, fixture) in fixtures.iter().enumerate() {
        for i in 0..=iterations(iters) {
            let input = match i {
                0 => fixture.clone(),
                _ => mutate(fixture, &mut Rng::new(i + ((f as u64) << 48))),
            };
            let mut ran = Ok(());
            let largest = super::alloc::largest_request(|| {
                ran = catch_unwind(AssertUnwindSafe(|| target(&input)));
            });
            assert!(ran.is_ok(), "{name}: panic, fixture {f} case {i}");
            assert!(
                largest <= super::alloc::limit(input.len()),
                "{name}: {largest} byte request for {} input bytes, fixture {f} case {i}",
                input.len()
            );
        }
    }
}

#[test]
fn mutations_repeat_for_a_seed_and_change_the_input() {
    let seed = vec![7u8; 256];
    let a = mutate(&seed, &mut Rng::new(3));
    assert_eq!(a, mutate(&seed, &mut Rng::new(3)));
    assert!((1..50).any(|i| mutate(&seed, &mut Rng::new(i)) != seed));
}
