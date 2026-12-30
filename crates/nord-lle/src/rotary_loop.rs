//! Opt-in To Rotary loop of the FX cores (`lle_engine_run --fx-to-rotary`,
//! `docs/research/lle-piano-to-rotary.md`). Default off.
//!
//! A layer with the amp type "To Rotary" leaves FX core 1 or 2 on a bus of its own instead of the
//! host mix, and comes back through the Leslie on PNO core 1. Per pass:
//!
//! 1. each FX core's newest bus block is copied into PNO core 1's receive block,
//! 2. PNO core 1's window writes are delivered to PNO core 2 (the alias of
//!    `oq36-pno-fx-transfer.md`),
//! 3. PNO core 2's organ words go to the FX cores' strip, as in the firmware routing.
//!
//! * VERIFIED (descriptors of the images, `the_images_wire_one_fx_bus_of_two_blocks_to_one_pno_block`): the FX cores share one
//!   transmit ring of 20 word units, core 1 then core 2, and PNO core 1 receives 40 word units.
//! * ASSUMED (listing reading, no check in the repository): the PNO core 1 rotary input routine adds word `k` and word `k + 20` of
//!   that block, so the order of the two FX cores does not change the sum.
//! * ASSUMED: that this transmitter and this receiver are wired together (the board is not in
//!   the images); the timing (the half that last changed, copied before the PNO core 1 pass).

use crate::arm::ArmHost;
use crate::engine::LleEngine;
use crate::fw_route::desc::{self, Desc};
use crate::fw_route::{organ, plan};
use nord_sharc::core::Core;
use nord_sharc::runner::audio_bus::{BusNode, PassHook, Route};
use std::path::Path;

/// VERIFIED (`the_images_wire_one_fx_bus_of_two_blocks_to_one_pno_block`, v1.66 images): words of one FX core's bus block.
const TX_WORDS: u32 = 20;
/// The receive block of PNO core 1: both FX blocks, one after the other.
const RX_WORDS: u32 = 2 * TX_WORDS;
/// The other core's `DM` window (`nord_sharc::core::window`).
const WINDOW: std::ops::Range<u32> = 0x0A20_0000..0x0A30_0000;

/// The strip base pointer of the FX cores (provenance at the definition).
const STRIP_PTR: u32 = crate::strip_tx::STRIP_PTR;

/// The two halves of a ring, as `DM` words in wire order.
type Halves = [Vec<u32>; 2];

/// The buffers of the loop, read from the images.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Bus transmit rings of FX core 1 and 2.
    pub tx: [Halves; 2],
    /// Receive ring of PNO core 1.
    pub rx: Halves,
    /// PNO core 2's strip link, for the organ words.
    pub strip: plan::Link,
}

/// The 1D rings with the wanted direction whose units all hold `words` words, each as its units in
/// ring order: `(core 0 or 1, DM words)`.
fn rings(descs: &[Desc], receive: bool, words: u32) -> Vec<Vec<(usize, Vec<u32>)>> {
    let want = |d: &Desc| !d.is_2d() && d.is_receive() == receive && d.xcnt == words;
    let mut seen: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    for first in descs.iter().filter(|d| want(d)) {
        let mut ring = Vec::new();
        let mut d = first;
        let mut closed = false;
        while !seen.contains(&d.at) {
            seen.push(d.at);
            let w = d.words();
            let core = w.first().map_or(0, |w| w.0);
            ring.push((core, w.into_iter().map(|w| w.1).collect()));
            closed = d.next == first.at;
            match descs.iter().find(|n| n.at == d.next && want(n)) {
                Some(n) => d = n,
                None => break,
            }
        }
        // closed rings only
        if closed {
            out.push(ring);
        }
    }
    out
}

/// The plan of the three images' descriptors; a missing ring is an error.
pub fn plan_of(pno: &[Desc], org: &[Desc], fx: &[Desc]) -> Result<Plan, String> {
    // one FX transmit ring: core 1, core 2, core 1, core 2
    let tx = rings(fx, false, TX_WORDS)
        .into_iter()
        .find(|r| r.iter().map(|u| u.0).eq([0, 1, 0, 1]))
        .ok_or_else(|| {
            format!("FX image: no {TX_WORDS} word bus ring alternating over the two cores")
        })?;
    let unit = |k: usize| tx[k].1.clone();
    let rx = rings(pno, true, RX_WORDS)
        .into_iter()
        .find(|r| r.iter().map(|u| u.0).eq([0, 0]))
        .ok_or_else(|| format!("PNO image: no {RX_WORDS} word receive ring on core 1"))?;
    let tone = |d: &str| {
        if d == "ORG" {
            org.to_vec()
        } else {
            pno.to_vec()
        }
    };
    let strip = plan::links(&tone, fx)?
        .into_iter()
        .find(|l| l.source == "pno2")
        .ok_or("no strip link of PNO core 2")?;
    Ok(Plan {
        tx: [[unit(0), unit(2)], [unit(1), unit(3)]],
        rx: [rx[0].1.clone(), rx[1].1.clone()],
        strip,
    })
}

/// Reads the plan from the L2 images under `dir`.
pub fn read_plan(dir: &Path) -> Result<Plan, String> {
    let l2 = |chip: &str| {
        let p = dir.join(chip).join("core1_l2.bin");
        std::fs::read(&p)
            .map(|b| desc::parse(&b))
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    plan_of(&l2("PNO")?, &l2("ORG")?, &l2("FX")?)
}

/// `routes` without those of the PNO chips: the loop takes the rotary through PNO core 2's organ
/// words, and the assumed routing would add the PNO cores' own outputs to FX core 1 a second time.
pub fn routes(names: &[String], routes: Vec<Route>) -> Vec<Route> {
    routes
        .into_iter()
        .filter(|r| !names.get(r.from).is_some_and(|n| n.starts_with("pno")))
        .collect()
}

/// A ring watched for the half that changed last.
#[derive(Default)]
struct Watch {
    seen: Halves,
    newest: usize,
}

impl Watch {
    fn of(ring: &Halves) -> Self {
        Self {
            seen: [vec![0; ring[0].len()], vec![0; ring[1].len()]],
            newest: 0,
        }
    }

    fn read(&mut self, c: &mut Core, ring: &Halves) {
        #[allow(clippy::needless_range_loop)]
        for h in 0..2 {
            let now: Vec<u32> = ring[h].iter().map(|&w| c.dm_read(w).unwrap_or(0)).collect();
            if now != self.seen[h] {
                self.seen[h] = now;
                self.newest = h;
            }
        }
    }
}

/// The receive half of the pass: the one the FX core's strip pointer names, else the first. The
/// pointer holds the base of receive block 0, `block` blocks below the link's own.
fn half_of(c: &mut Core, strip: &plan::Link) -> usize {
    let block0 = strip.rx[1]
        .base
        .wrapping_sub(strip.block as u32 * plan::BLOCK_WORDS);
    usize::from(c.dm_read(STRIP_PTR) == Ok(block0))
}

struct Hook {
    plan: Plan,
    pno: [usize; 2],
    fx: [usize; 2],
    bus: [Watch; 2],
    strip: Watch,
    /// Kept buffer of the window writes of PNO core 1.
    window: Vec<(u32, u32)>,
}

fn core(nodes: &mut [Box<dyn BusNode>], i: usize) -> Option<&mut Core> {
    nodes[i].core_mut()
}

impl PassHook for Hook {
    fn before(&mut self, node: usize, nodes: &mut [Box<dyn BusNode>]) {
        if node == self.pno[0] {
            let Some(c) = core(nodes, node) else { return };
            let block: Vec<u32> = self
                .bus
                .iter()
                .flat_map(|w| w.seen[w.newest].iter().copied())
                .collect();
            for half in &self.plan.rx {
                for (&dm, &v) in half.iter().zip(&block) {
                    let _ = c.dm_write(dm, v);
                }
            }
        }
        if node == self.fx[0] {
            let newest = self.strip.newest;
            let mut words = self.strip.seen[newest].clone();
            organ::both_passes(
                &mut words,
                &self.strip.seen[1 - newest],
                &self.strip.seen[newest],
            );
            let Some(c) = core(nodes, node) else { return };
            let rx = &self.plan.strip.rx[half_of(c, &self.plan.strip)].words;
            for k in organ::wire_range() {
                let (Some(&(f, dm)), Some(&v)) = (rx.get(k), words.get(k)) else {
                    continue;
                };
                if let Some(c) = core(nodes, self.fx[f]) {
                    let _ = c.dm_write(dm, v);
                }
            }
        }
    }

    fn after(&mut self, node: usize, nodes: &mut [Box<dyn BusNode>]) {
        for k in 0..2 {
            if node == self.fx[k] {
                if let Some(c) = core(nodes, node) {
                    self.bus[k].read(c, &self.plan.tx[k]);
                }
            }
        }
        if node == self.pno[0] {
            if let Some(c) = core(nodes, node) {
                c.swap_window_writes(&mut self.window);
            }
            if let Some(c) = core(nodes, self.pno[1]) {
                for (a, v) in self.window.drain(..) {
                    let _ = c.dm_write(a - WINDOW.start, v);
                }
            }
        }
        if node == self.pno[1] {
            if let Some(c) = core(nodes, node) {
                self.strip.read(c, &self.plan.strip.tx);
            }
        }
    }
}

impl<A: ArmHost> LleEngine<A> {
    /// Turns the To Rotary loop on. It needs PNO and FX, both cores each, and the assumed
    /// routing (the firmware routing owns the pass hook).
    pub fn set_rotary_loop(&mut self, plan: Plan) -> Result<(), String> {
        let names = self.node_names().to_vec();
        let at = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .ok_or_else(|| format!("the To Rotary loop needs the {n} chip"))
        };
        let pno = [at("pno1")?, at("pno2")?];
        let fx = [at("fx1")?, at("fx2")?];
        self.bus.nodes_mut()[pno[0]]
            .core_mut()
            .ok_or("the To Rotary loop needs the PNO core 1")?
            .set_window_log(Some(WINDOW));
        let hook = Hook {
            bus: [Watch::of(&plan.tx[0]), Watch::of(&plan.tx[1])],
            strip: Watch::of(&plan.strip.tx),
            window: Vec::new(),
            plan,
            pno,
            fx,
        };
        self.bus.set_pass_hook(Some(Box::new(hook)));
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod route_tests {
    use super::*;
    use crate::arm::FakeArm;
    use crate::engine::Precision;
    use nord_sharc::runner::audio_bus::Dest;

    #[test]
    fn only_the_pno_routes_are_dropped_and_a_missing_chip_is_named() {
        let names: Vec<String> = ["pno1", "pno2", "fx1", "fx2"].map(String::from).into();
        let route = |from| Route {
            from,
            to: Dest::Host,
            gain: 1.0,
        };
        let kept = routes(&names, (0..4).map(route).collect());
        assert_eq!(kept.iter().map(|r| r.from).collect::<Vec<_>>(), [2, 3]);
        let plan = Plan {
            tx: Default::default(),
            rx: Default::default(),
            strip: plan::Link {
                source: "pno2",
                block: 2,
                tx: Default::default(),
                rx: std::array::from_fn(|_| plan::RxHalf {
                    base: 0,
                    words: Vec::new(),
                }),
            },
        };
        let mut e = LleEngine::new(FakeArm::default(), vec![], vec![], Precision::Exact).unwrap();
        let err = e.set_rotary_loop(plan).unwrap_err();
        assert!(err.contains("pno1"), "{err}");
    }
}
