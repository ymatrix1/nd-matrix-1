//! Routing of the tone chips into the FX cores as the firmware's own SPORT DMA descriptors lay it
//! out (D482, `lle_engine_run --fx-routing firmware`, `docs/research/lle-fx-routing.md`). It is the
//! default of `lle_engine_run` where it can run (D1751). The library keeps `load::default_routes`
//! and its digests unless a caller sets the plan.
//!
//! Per FX pass, each tone chip's newest transmit half is copied word for word into its receive
//! block (even wire words to FX core 1, odd to FX core 2, as the receive descriptors say; the voice
//! buses take both passes since the last FX pass at the opt-out half rate, [`voice`]; by default
//! the FX cores run at the firmware pass rate, [`rate`]), and
//! FX core 2's output goes to the FX core 1 strip words it addresses. The host is FX core 1 alone.
//! The SY frame goes to the three synth cores before their passes ([`sy`], D1106), and the SMP's
//! transmit units into both FX cores ([`smp`]). The voice cores' pitch words reach the SY through
//! the engine's own link (`crate::sy_pitch`), with either routing. PNO core 2's organ words
//! come from both tone passes of the FX pass ([`organ`]).
//!
//! * VERIFIED (descriptors of the images): buffer addresses, word order, the split over the two FX
//!   cores. VERIFIED (`oq36-pno-fx-transfer.md`): PNO core 1 writes into PNO core 2's buffers
//!   through the `0x0A2xxxxx` window, delivered here right after the PNO core 1 pass.
//!   Checked by `tests/fw_route_descriptors.rs`, `src/fw_values_dsp_tests.rs` (the window writes).
//! * ASSUMED: the pairing of transmitter and receive block ([`plan::SOURCES`]); the timing (the
//!   transmit half that last changed, copied before the FX pass, so a tone chip that ran twice
//!   since keeps only its newer half); FX core 2's output reaching FX core 1 one pass later.
//!
//! Checks: `the_descriptors_of_the_images_say_what_the_research_note_says`,
//! `pno_core_1_writes_the_other_core_through_the_window`.

pub mod desc;
mod footprint;
mod levels;
pub mod organ;
pub mod plan;
pub mod rate;
pub mod smp;
pub mod sy;
mod voice;
pub mod wire;

pub use levels::{report, Levels};

use crate::arm::ArmHost;
use crate::engine::LleEngine;
use crate::load::Images;
use levels::FX2_ROW;
use nord_sharc::core::Core;
use nord_sharc::runner::audio_bus::{BusNode, Dest, PassHook, Route};
use plan::{Link, RxHalf};
use smp::SmpFeed;
use std::path::Path;
use sy::SyFeed;

/// The transmitter whose strip carries the organ lane (`lle-fx-routing.md` section 4).
const ORGAN_SOURCE: &str = "pno2";

/// VERIFIED (`docs/research/lle-fx-stage-install.md` round 41): FX cores keep the strip base of the
/// pass in `DM(0xC02C5)`.
/// Check: `the_fx_cores_keep_the_strip_and_output_pointers_the_router_reads`.
pub(crate) const STRIP_PTR: u32 = 0xC_02C5;
/// VERIFIED (`nord_sharc::runner::fx_run::FX2`): FX core 2 keeps its output pointer here.
/// Check: `the_fx_cores_keep_the_strip_and_output_pointers_the_router_reads`.
pub(crate) const FX2_OUT_PTR: u32 = 0xC_03D7;
/// Words of one FX core 2 output block: 4 stereo frames (`fx_run::FX2`).
pub(crate) const FX2_OUT_WORDS: u32 = 8;
/// VERIFIED (`docs/research/lle-fx-stage-install.md` round 24): an FX strip half is 260 words.
/// Check: `the_fx_cores_keep_the_strip_and_output_pointers_the_router_reads`.
pub(crate) const STRIP_WORDS: u32 = 0x104;
/// VERIFIED (`nord_sharc::core::periph::sport` and its tests): global word address of `DM(0)` of core 1.
/// Check: `the_fx_cores_keep_the_strip_and_output_pointers_the_router_reads`.
pub(crate) const CORE1_GLOBAL: u32 = 0x0A00_0000;
/// The other core's `DM` window (`nord_sharc::core::window`).
pub(crate) const WINDOW: std::ops::Range<u32> = 0x0A20_0000..0x0A30_0000;
/// Opt-in environment switch that forwards `PNO SPORT1A` (`PNO core 2 DM(0xB00C8)` / `0xC00C8`,
/// 20 words per half) to `ORG SPORT3B` (`ORG core 1` and `2 DM(0xB00C8)` / `0xC00C8`). Default off.
///
/// EMPIRICAL (`docs/research/dsp-port-topology.md` s3, s4, v1.66 listing reading): `PNO core 1`
/// writes `0x0A2B00C8` / `+0x12` via `DM(0xB0159)`/`DM(0xB015A)` (`0x2421ec..0x242206`), and
/// `PNO2`, `ORG1` and `ORG2` run the identical `DM(0xB2EF8)` reader. ASSUMED: the physical board
/// net between `PNO SPORT1A` and `ORG SPORT3B` (no schematic, OQ105). The forwarding helper is
/// unit-tested by `forward_pno_ctrl_copies_both_halves_to_both_org_cores`.
pub const PNO_TO_ORG_ENV: &str = "NS4_LLE_PNO_TO_ORG";
const PNO_CTRL_HALVES: [u32; 2] = [0xB_00C8, 0xC_00C8];
const PNO_CTRL_WORDS: u32 = 20;

/// The descriptor plan of an image directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Tone chip strips into the FX cores.
    pub links: Vec<Link>,
    /// The synth cores' rings for the SY frame.
    pub sy: Vec<sy::Ring>,
    /// The FX receive slots of the SMP units.
    pub smp: smp::Slots,
    /// The descriptor images, for the DMA wire ([`wire`]).
    pub l2: wire::L2Images,
}

/// Reads the plan from the L2 images under `dir`.
pub fn read_plan(dir: &Path) -> Result<Plan, String> {
    let image = |chip: &str| {
        let p = dir.join(chip).join("core1_l2.bin");
        std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    let l2 = [image("FX")?, image("PNO")?, image("ORG")?];
    let [fx, pno, org] = [0, 1, 2].map(|k| desc::parse(&l2[k]));
    let tone = |d: &str| if d == "ORG" { org.clone() } else { pno.clone() };
    Ok(Plan {
        links: plan::links(&tone, &fx)?,
        sy: sy::rx_rings(&tone)?,
        smp: smp::rx_slots(&fx)?,
        l2,
    })
}

/// The host routes of this wiring: FX core 1 to the host. The other sources reach the FX cores,
/// and the SY frame the synth cores, through the hook, not through the bus.
pub fn routes(names: &[String]) -> Result<Vec<Route>, String> {
    let fx1 = names
        .iter()
        .position(|x| x == "fx1")
        .ok_or("--fx-routing firmware needs FX core 1")?;
    Ok(vec![Route {
        from: fx1,
        to: Dest::Host,
        gain: 1.0,
    }])
}

struct Wire {
    node: usize,
    row: usize,
    link: Link,
    seen: [Vec<u32>; 2],
    newest: usize,
    /// The half whose organ words changed last.
    organ: usize,
    /// The half whose voice buses changed last (they need not move with the other words).
    voice_half: usize,
    /// That half after each of the last two passes, oldest first ([`voice`]).
    passes: [Vec<u32>; 2],
    /// Kept buffers of a pass: the half just read and the words to deliver.
    now: Vec<u32>,
    words: Vec<u32>,
}

struct Hook {
    wires: Vec<Wire>,
    /// `None` without an SY chip.
    sy: Option<SyFeed>,
    /// `None` without an SMP chip.
    smp: Option<SmpFeed>,
    /// `(PNO core 1, PNO core 2)` of the window writes.
    alias: Option<(usize, usize)>,
    /// `ORG` core 1 and 2 nodes for opt-in `PNO SPORT1A -> ORG SPORT3B`.
    org: [Option<usize>; 2],
    /// Forward `PNO2 DM(0xB00C8)` / `0xC00C8` into `ORG1` and `ORG2` ([`PNO_TO_ORG_ENV`]).
    pno_to_org: bool,
    fx: [Option<usize>; 2],
    levels: Levels,
    /// One FX pass per tone pass ([`rate`]).
    fw_rate: bool,
    /// The strips move over the SPORT DMA model instead of the pass copy ([`wire`]).
    dma: Option<wire::SportWire>,
    /// The last node `before` saw: a lower one starts the next tick.
    last: Option<usize>,
    /// Kept buffer of the window writes of PNO core 1.
    window: Vec<(u32, u32)>,
}

fn core(nodes: &mut [Box<dyn BusNode>], i: usize) -> Option<&mut Core> {
    nodes[i].core_mut()
}

fn read_into(c: &mut Core, words: &[u32], out: &mut Vec<u32>) {
    out.clear();
    out.extend(words.iter().map(|&w| c.dm_read(w).unwrap_or(0)));
}

/// The strip base of the pass of an FX core: its pointer word when it names one of the two halves,
/// else the first half.
fn half_of<'a>(c: &mut Core, rx: &'a [RxHalf; 2], block0: &[u32; 2]) -> &'a RxHalf {
    let base = c.dm_read(STRIP_PTR).unwrap_or(0);
    &rx[usize::from(base == block0[1])]
}

impl PassHook for Hook {
    fn before(&mut self, node: usize, nodes: &mut [Box<dyn BusNode>]) {
        if let Some(dma) = &mut self.dma {
            if self.last.is_none_or(|last| node <= last) {
                let levels = self.levels.clone();
                dma.period(nodes, |row, core, v| levels.note(row, core, v));
            }
            self.last = Some(node);
        }
        if let Some(sy) = &self.sy {
            sy.feed(node, nodes, &self.levels);
        }
        let (Some(fx1), fx2) = (self.fx[0], self.fx[1]) else {
            return;
        };
        if node != fx1 || self.wires.is_empty() {
            return;
        }
        let block0 = self.strip_bases();
        if let Some(smp) = &mut self.smp {
            let Some(c1) = core(nodes, fx1) else { return };
            let half = usize::from(c1.dm_read(STRIP_PTR) == Ok(block0[1]));
            smp.deliver(half, self.fx, nodes, &self.levels);
        }
        if self.dma.is_some() {
            return;
        }
        for w in &mut self.wires {
            let is_organ = w.link.source == ORGAN_SOURCE;
            if self.fw_rate {
                let lane = is_organ.then(|| w.seen[w.organ].as_slice());
                rate::one_pass(&w.seen[w.newest], &w.seen[w.voice_half], lane, &mut w.words);
            } else {
                voice::halve_rate(&w.seen[w.newest], &w.passes, &mut w.words);
                if is_organ {
                    organ::both_passes(&mut w.words, &w.seen[1 - w.organ], &w.seen[w.organ]);
                }
            }
            let Some(c1) = core(nodes, fx1) else { return };
            let rx = &half_of(c1, &w.link.rx, &block0).words;
            for (&(k, dm), &v) in rx.iter().zip(&w.words) {
                let Some(n) = [Some(fx1), fx2][k] else {
                    continue;
                };
                if let Some(c) = core(nodes, n) {
                    let _ = c.dm_write(dm, v);
                    self.levels.note(w.row, k, v);
                }
            }
        }
    }

    fn before_touches(&self, node: usize) -> u64 {
        if self.dma.is_some() {
            return u64::MAX;
        }
        self.reads_before(node)
    }

    fn after_writes(&self, node: usize) -> u64 {
        self.writes_after(node)
    }

    fn after(&mut self, node: usize, nodes: &mut [Box<dyn BusNode>]) {
        if let Some((from, to)) = self.alias {
            if node == from {
                if let Some(c) = core(nodes, from) {
                    c.swap_window_writes(&mut self.window);
                }
                if let Some(c) = core(nodes, to) {
                    for (a, v) in self.window.drain(..) {
                        let _ = c.dm_write(a - WINDOW.start, v);
                    }
                }
                if self.pno_to_org {
                    forward_pno_ctrl(to, self.org, nodes);
                }
            }
        }
        if let Some(smp) = &mut self.smp {
            if smp.smp == node {
                smp.collect(nodes);
            }
        }
        for w in &mut self.wires {
            if w.node != node {
                continue;
            }
            let Some(c) = core(nodes, node) else { continue };
            for h in 0..2 {
                read_into(c, &w.link.tx[h], &mut w.now);
                if w.now != w.seen[h] {
                    if organ::changed(&w.seen[h], &w.now) {
                        w.organ = h;
                    }
                    if voice::changed(&w.seen[h], &w.now) {
                        w.voice_half = h;
                    }
                    std::mem::swap(&mut w.seen[h], &mut w.now);
                    w.newest = h;
                }
            }
            w.passes.swap(0, 1);
            w.passes[1].clone_from(&w.seen[w.voice_half]);
        }
        if self.fx[1] == Some(node) {
            self.return_fx2(nodes);
        }
    }
}

fn forward_pno_ctrl(pno2: usize, org: [Option<usize>; 2], nodes: &mut [Box<dyn BusNode>]) {
    let Some(src) = core(nodes, pno2) else {
        return;
    };
    let halves: [[u32; PNO_CTRL_WORDS as usize]; 2] = PNO_CTRL_HALVES.map(|base| {
        let mut buf = [0u32; PNO_CTRL_WORDS as usize];
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = src.dm_read(base + i as u32).unwrap_or(0);
        }
        buf
    });
    for dst_idx in org.into_iter().flatten() {
        if let Some(dst) = core(nodes, dst_idx) {
            for (base, buf) in PNO_CTRL_HALVES.iter().zip(&halves) {
                for (i, &v) in buf.iter().enumerate() {
                    let _ = dst.dm_write(base + i as u32, v);
                }
            }
        }
    }
}

impl Hook {
    /// The two strip bases (ring halves of receive block 0).
    fn strip_bases(&self) -> [u32; 2] {
        self.wires
            .iter()
            .find(|w| w.link.block == 0)
            .map_or([0, 0], |w| [w.link.rx[0].base, w.link.rx[1].base])
    }

    /// FX core 2's output block, at the address it points to in FX core 1's memory, moved to the
    /// same strip offset of the half FX core 1 reads.
    fn return_fx2(&mut self, nodes: &mut [Box<dyn BusNode>]) {
        let [Some(fx1), Some(fx2)] = self.fx else {
            return;
        };
        let bases = self.strip_bases();
        let Some(c2) = core(nodes, fx2) else { return };
        let ptr = c2.dm_read(FX2_OUT_PTR).unwrap_or(0);
        let out: [u32; FX2_OUT_WORDS as usize] =
            std::array::from_fn(|k| c2.dm_read(ptr.wrapping_add(k as u32)).unwrap_or(0));
        let dm = wire::fx1_word(ptr);
        // the half the pointer lies in: the nearest strip base below it
        let Some(base) = bases.iter().filter(|&&b| b <= dm).max() else {
            return;
        };
        let off = dm - base;
        // a pointer that is not inside the strip is not copied anywhere
        if off > STRIP_WORDS - FX2_OUT_WORDS {
            return;
        }
        let dma = self.dma.is_some();
        let Some(c1) = core(nodes, fx1) else { return };
        let read_base = if c1.dm_read(STRIP_PTR) == Ok(bases[1]) {
            bases[1]
        } else {
            bases[0]
        };
        // with the DMA wire both cores follow the ring halves, so the store lands where FX core 2
        // addresses it
        let to = if dma { dm } else { read_base + off };
        for (k, v) in out.into_iter().enumerate() {
            let _ = c1.dm_write(to + k as u32, v);
            self.levels.note(FX2_ROW, 0, v);
        }
    }
}

impl<A: ArmHost> LleEngine<A> {
    /// Turns the firmware wiring on. The engine must have been built with [`routes`]. Refused next
    /// to the core aliases or strip transmits, which model parts of the same path.
    /// [`rate::FX_FW_RATE_ENV`] picks the FX pass rate.
    pub fn set_fw_routing(&mut self, plan: Plan) -> Result<Levels, String> {
        let fw_rate = rate::enabled(std::env::var(rate::FX_FW_RATE_ENV).ok().as_deref());
        self.set_fw_routing_at(plan, fw_rate)
    }

    /// [`LleEngine::set_fw_routing`] with the FX pass rate given (`fw_rate`: the firmware's).
    pub fn set_fw_routing_at(&mut self, plan: Plan, fw_rate: bool) -> Result<Levels, String> {
        let asked = std::env::var(wire::ENV).ok();
        self.set_fw_routing_with(plan, fw_rate, crate::load::opt_in_value(asked.as_deref()))
    }

    /// [`LleEngine::set_fw_routing_at`] with the DMA wire given ([`wire`]).
    pub fn set_fw_routing_with(
        &mut self,
        plan: Plan,
        fw_rate: bool,
        dma_wire: bool,
    ) -> Result<Levels, String> {
        if !self.core_alias.is_empty() || !self.strip_tx.is_empty() {
            return Err("the firmware routing cannot be combined with core aliases".into());
        }
        let names = self.node_names().to_vec();
        let at = |n: &str| names.iter().position(|x| x == n);
        let fx = [at("fx1"), at("fx2")];
        if fx[0].is_none() {
            return Err("the firmware routing needs FX core 1".into());
        }
        let sy = match at("sy") {
            None => None,
            Some(n) => {
                let c = self.bus.nodes_mut()[n]
                    .core_mut()
                    .ok_or("the firmware routing needs the SY core")?;
                sy::check_tx(c)?;
                let rings = plan
                    .sy
                    .into_iter()
                    .filter_map(|r| Some((at(r.dest)?, r)))
                    .collect();
                Some(SyFeed { sy: n, rings })
            }
        };
        let smp = match at("smp") {
            None => None,
            Some(n) => {
                if !self.bus.nodes_mut()[n].set_unit_port(true) {
                    return Err("the firmware routing needs the SMP transmit units".into());
                }
                Some(SmpFeed {
                    smp: n,
                    slots: plan.smp,
                    pending: Vec::new(),
                })
            }
        };
        if dma_wire && !fw_rate {
            return Err(format!("{} needs the firmware FX pass rate", wire::ENV));
        }
        let dma = if dma_wire {
            let w = wire::SportWire::new(self.bus.nodes_mut(), &names, &plan.l2, &plan.links)?;
            for n in w.selected() {
                if !self.bus.nodes_mut()[n].set_dma_select(true) {
                    return Err(format!("{}: not a core node", names[n]));
                }
            }
            Some(w)
        } else {
            None
        };
        let wires = plan
            .links
            .into_iter()
            .map(|link| {
                let node = at(link.source).ok_or_else(|| {
                    format!("the firmware routing needs the {} chip", link.source)
                })?;
                Ok(Wire {
                    node,
                    row: link.block.min(2),
                    seen: [vec![0; link.tx[0].len()], vec![0; link.tx[1].len()]],
                    newest: 0,
                    organ: 0,
                    voice_half: 0,
                    passes: [vec![0; link.tx[0].len()], vec![0; link.tx[0].len()]],
                    now: Vec::new(),
                    words: Vec::new(),
                    link,
                })
            })
            .collect::<Result<_, String>>()?;
        for n in fx.into_iter().flatten() {
            if !self.bus.nodes_mut()[n].detach_input() {
                return Err(format!("{}: cannot take its input from memory", names[n]));
            }
        }
        if fw_rate {
            for n in fx.into_iter().flatten() {
                if !self.bus.nodes_mut()[n].set_fx_fw_rate(true) {
                    return Err(format!("{}: not an FX core node", names[n]));
                }
            }
        }
        let alias = at("pno1").zip(at("pno2"));
        let org = [at("org1"), at("org2")];
        let pno_to_org = crate::load::opt_in_value(std::env::var(PNO_TO_ORG_ENV).ok().as_deref());
        if let Some((from, _)) = alias {
            if let Some(c) = self.bus.nodes_mut()[from].core_mut() {
                c.set_window_log(Some(WINDOW));
            }
        }
        let levels = Levels::new(fw_rate);
        self.bus.set_pass_hook(Some(Box::new(Hook {
            wires,
            sy,
            smp,
            alias,
            org,
            pno_to_org,
            fx,
            levels: levels.clone(),
            fw_rate,
            dma,
            last: None,
            window: Vec::new(),
        })));
        Ok(levels)
    }
}

/// Loads the plan for `images` read from `dir`; an error names the missing piece.
pub fn plan_for(dir: &Path, images: &Images) -> Result<Plan, String> {
    if images.chips.is_empty() {
        return Err("--fx-routing firmware needs the DSP images".into());
    }
    read_plan(dir)
}

#[cfg(test)]
mod rate_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod strip_tests {
    use super::*;

    #[test]
    fn the_strip_pointer_picks_the_receive_half() {
        let half = |base| RxHalf {
            base,
            words: Vec::new(),
        };
        let rx = [half(0x40), half(0x240)];
        let mut c = Core::new(&[]);
        for (pointer, want) in [(0, 0x40), (0x40, 0x40), (0x240, 0x240)] {
            c.dm_write(STRIP_PTR, pointer).unwrap();
            assert_eq!(half_of(&mut c, &rx, &[0x40, 0x240]).base, want);
        }
    }

    #[test]
    fn forward_pno_ctrl_copies_both_halves_to_both_org_cores() {
        struct Stub(Core);
        impl BusNode for Stub {
            fn in_frames(&self) -> usize {
                0
            }
            fn run_pass(&mut self, _: &[[f32; 2]]) -> Result<Vec<[f32; 2]>, String> {
                Ok(Vec::new())
            }
            fn core_mut(&mut self) -> Option<&mut Core> {
                Some(&mut self.0)
            }
        }

        let mut pno2 = Core::new(&[]);
        for (h, &base) in PNO_CTRL_HALVES.iter().enumerate() {
            for i in 0..PNO_CTRL_WORDS {
                pno2.dm_write(base + i, 0x1000 * (h as u32 + 1) + i)
                    .unwrap();
            }
        }
        let mut nodes: Vec<Box<dyn BusNode>> = vec![
            Box::new(Stub(pno2)),
            Box::new(Stub(Core::new(&[]))),
            Box::new(Stub(Core::new(&[]))),
        ];
        forward_pno_ctrl(0, [Some(1), Some(2)], &mut nodes);
        for dst in [1, 2] {
            let c = core(&mut nodes, dst).unwrap();
            for (h, &base) in PNO_CTRL_HALVES.iter().enumerate() {
                for i in 0..PNO_CTRL_WORDS {
                    assert_eq!(c.dm_read(base + i).unwrap(), 0x1000 * (h as u32 + 1) + i);
                }
            }
        }
    }
}
