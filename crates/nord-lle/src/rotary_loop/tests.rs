//! The loop on synthetic descriptors and memory-only chips.

use super::*;
use crate::arm::FakeArm;
use crate::engine::{ChipNode, Precision};
use crate::fw_route::desc::parse;
use crate::fw_route::desc::tests::l2_with;
use crate::fw_route::plan::tests::{fx_l2, tone_l2};
use nord_sharc::runner::audio_bus::Frame;

/// A chip that is only a memory: a pass does nothing.
struct Memory(Core);

impl BusNode for Memory {
    fn in_frames(&self) -> usize {
        0
    }
    fn core_mut(&mut self) -> Option<&mut Core> {
        Some(&mut self.0)
    }
    fn run_pass(&mut self, _: &[Frame]) -> Result<Vec<Frame>, String> {
        Ok(vec![])
    }
}

const NAMES: [&str; 4] = ["pno1", "pno2", "fx1", "fx2"];

/// Byte address of `DM` word `w` of core `c` (0 or 1).
fn byte(c: u32, w: u32) -> u32 {
    0x2800_0000 + c * desc::CORE_SPAN + 4 * w
}

/// A ring of 1D units of `words` words at `(core, DM word)`, `receive` or transmit.
fn ring_l2(units: &[(u32, u32)], words: u32, receive: bool) -> Vec<desc::Desc> {
    let cfg = if receive { 0x0004_4227 } else { 0x0004_4225 };
    let at = |k: usize| 0x2000_4000 + 0x14 * (k % units.len()) as u32;
    let d: Vec<[u32; 5]> = units
        .iter()
        .enumerate()
        .map(|(k, &(c, w))| [at(k + 1), byte(c, w), cfg, words, 4])
        .collect();
    parse(&l2_with(&d.iter().map(|d| &d[..]).collect::<Vec<_>>()))
}

/// The FX bus ring: core 1 and core 2 in turn, ping at DM 0x600, pong at DM 0x700.
fn bus_ring() -> Vec<desc::Desc> {
    ring_l2(&[(0, 0x600), (1, 0x600), (0, 0x700), (1, 0x700)], 20, false)
}

fn test_plan() -> Plan {
    let mut fx = parse(&fx_l2());
    fx.extend(bus_ring());
    let mut pno = parse(&tone_l2(&[1]));
    pno.extend(ring_l2(&[(0, 0x800), (0, 0x900)], 40, true));
    plan_of(&pno, &parse(&tone_l2(&[0, 1])), &fx).unwrap()
}

fn engine() -> LleEngine<FakeArm> {
    let chips = NAMES
        .iter()
        .enumerate()
        .map(|(i, n)| ChipNode {
            comm: i as u8,
            core: 0,
            name: (*n).into(),
            node: Box::new(Memory(Core::new(&[]))),
        })
        .collect();
    LleEngine::new(FakeArm::default(), chips, vec![], Precision::Exact).unwrap()
}

fn dm(e: &mut LleEngine<FakeArm>, n: usize) -> &mut Core {
    e.bus.nodes_mut()[n].core_mut().unwrap()
}

fn run(e: &mut LleEngine<FakeArm>) {
    for _ in 0..4 {
        e.step().unwrap();
    }
}

#[test]
fn the_plan_takes_the_two_fx_blocks_and_the_forty_word_receiver() {
    let p = test_plan();
    assert_eq!((p.tx[0][0][0], p.tx[0][1][0]), (0x600, 0x700));
    assert_eq!((p.tx[1][0].len(), p.rx[0].len()), (20, 40));
    assert_eq!((p.rx[0][0], p.rx[1][0]), (0x800, 0x900));
    assert_eq!(p.strip.source, "pno2");
}

#[test]
fn a_missing_or_open_ring_is_refused() {
    let tone = parse(&tone_l2(&[1]));
    let org = parse(&tone_l2(&[0, 1]));
    let fx = parse(&fx_l2());
    let err = plan_of(&tone, &org, &fx).unwrap_err();
    assert!(err.contains("bus ring"), "{err}");
    // one core only is not the FX bus
    let mut one = fx.clone();
    one.extend(ring_l2(&[(0, 0x600), (0, 0x700)], 20, false));
    assert!(plan_of(&tone, &org, &one).is_err());
    let mut both = fx;
    both.extend(bus_ring());
    let err = plan_of(&tone, &org, &both).unwrap_err();
    assert!(err.contains("receive ring"), "{err}");
    // a chain that does not come back to its first unit is not a ring
    let mut open = bus_ring();
    open[3].next = 0;
    assert!(rings(&open, false, 20).is_empty());
}

#[test]
fn the_fx_bus_reaches_the_rotary_block_and_the_organ_words_reach_the_strip() {
    let mut e = engine();
    let plan = test_plan();
    e.set_rotary_loop(plan.clone()).unwrap();
    dm(&mut e, 2).dm_write(0x600, 11).unwrap();
    dm(&mut e, 3).dm_write(0x600 + 1, 22).unwrap();
    // PNO core 2's first organ word, left column
    let organ_word = plan.strip.tx[0][organ::wire_range().start];
    dm(&mut e, 1).dm_write(organ_word, 33).unwrap();
    // PNO core 1 writes through the window into core 2
    dm(&mut e, 0).dm_write(WINDOW.start + 0x40, 44).unwrap();
    run(&mut e);
    for half in &plan.rx {
        let pno = dm(&mut e, 0);
        assert_eq!(pno.dm_read(half[0]), Ok(11));
        assert_eq!(pno.dm_read(half[20 + 1]), Ok(22));
    }
    assert_eq!(dm(&mut e, 1).dm_read(0x40), Ok(44));
    let got: Vec<u32> = organ::wire_range()
        .map(|k| {
            let (f, w) = plan.strip.rx[0].words[k];
            dm(&mut e, 2 + f).dm_read(w).unwrap()
        })
        .collect();
    assert!(got.contains(&33), "{got:?}");
}

#[test]
fn the_strip_half_follows_the_pointer_of_receive_block_zero() {
    let strip = test_plan().strip;
    let block0 = |h: usize| strip.rx[h].base - strip.block as u32 * plan::BLOCK_WORDS;
    let mut c = Core::new(&[]);
    for (pointer, want) in [(0, 0), (block0(0), 0), (block0(1), 1)] {
        c.dm_write(STRIP_PTR, pointer).unwrap();
        assert_eq!(half_of(&mut c, &strip), want);
    }
}
