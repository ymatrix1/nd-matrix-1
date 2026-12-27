//! The chip to chip wire over the SPORT DMA model (bean `ns4-sp0r`), opt-in [`ENV`].
//!
//! Instead of the pass copy of the strips (D482), each of the FX, PNO and ORG chips gets one
//! [`Sc57x`] that is programmed with the chip's own `DSCPTR_NXT` / `CFG` register writes, read back
//! from its core 1, and walks the descriptors of its L2 image (D364). One tick is one period: every
//! tone transmit channel of a strip moves one ring half into the FX receive channel of the same
//! block, and the half-selector word of every strip core is set to what its firmware's timer
//! interrupt would have sampled in the period before (`docs/research/dsp-pass-phase.md`).
//!
//! * VERIFIED (descriptors and registers of the images): the channels, buffers, ring order and the
//!   split over the two FX cores. Check: `tests/fw_route_descriptors.rs`,
//!   `the_wire_is_found_in_the_registers_of_the_booted_chips`.
//! * ASSUMED: which transmitter is wired to which receive channel ([`super::plan::SOURCES`], no
//!   schematic, OQ105); that the rings of all chips switch halves together (one frame sync).

use super::desc::{self, Desc};
use super::plan::Link;
use super::{CORE1_GLOBAL, WINDOW};
use nord_sharc::core::periph::{Bus, Sc57x};
use nord_sharc::runner::audio_bus::BusNode;

/// Environment switch of the DMA wire (firmware routing at the firmware FX rate only). Default off.
pub const ENV: &str = "NS4_LLE_SPORT_WIRE";

/// VERIFIED (`nord_sharc::core::periph::sc57x`): SPORT0A's `DSCPTR_NXT`; channels are `0x80` apart.
/// Check: `the_wire_is_found_in_the_registers_of_the_booted_chips`.
const SPORT0A: u32 = 0x3102_2000;
/// VERIFIED (same): offset of `CFG`.
/// Check: `the_wire_is_found_in_the_registers_of_the_booted_chips`.
const CFG: u32 = 0x08;

/// The cores that follow a half-selector word: node name, chip, DMA channel whose start address
/// the firmware samples, selector word.
///
/// VERIFIED (`dsp-pass-phase.md` s1, listings of the v1.66 images): each of these cores reads
/// `ADDRSTART` of that channel in its timer interrupt and compares the word, at the start of its
/// next pass, with the first buffer of the ring.
/// Check: `the_wire_is_found_in_the_registers_of_the_booted_chips`.
const SELECTORS: [(&str, usize, usize, u32); 6] = [
    ("pno1", PNO, 1, 0xB_0158),
    ("pno2", PNO, 1, 0xB_2EF3),
    ("org1", ORG, 2, 0xB_2EF3),
    ("org2", ORG, 2, 0xB_2EF3),
    ("fx1", FX, 4, 0xC_0450),
    ("fx2", FX, 4, 0xC_03D3),
];

const FX: usize = 0;
const PNO: usize = 1;
const ORG: usize = 2;
/// Core 1 and core 2 node names per chip, in [`FX`], [`PNO`], [`ORG`] order.
const CHIPS: [[&str; 2]; 3] = [["fx1", "fx2"], ["pno1", "pno2"], ["org1", "org2"]];

/// The L2 images of FX, PNO and ORG (the descriptor tables).
pub type L2Images = [Vec<u8>; 3];

/// Memory of one chip as its DMA sees it: core 1 words, core 2 through the window.
struct Mem<'a> {
    nodes: &'a mut [Box<dyn BusNode>],
    cores: [Option<usize>; 2],
}

impl Mem<'_> {
    fn at(&self, addr: u32) -> (Option<usize>, u32) {
        if WINDOW.contains(&addr) {
            (self.cores[1], addr - WINDOW.start)
        } else {
            (self.cores[0], addr)
        }
    }
}

impl Bus for Mem<'_> {
    fn read32(&mut self, addr: u32) -> u32 {
        let (node, dm) = self.at(addr);
        node.and_then(|n| self.nodes[n].core_mut())
            .and_then(|c| c.dm_read(dm).ok())
            .unwrap_or(0)
    }

    fn write32(&mut self, addr: u32, value: u32) {
        let (node, dm) = self.at(addr);
        if let Some(c) = node.and_then(|n| self.nodes[n].core_mut()) {
            let _ = c.dm_write(dm, value);
        }
    }
}

struct Chip {
    dma: Sc57x,
    cores: [Option<usize>; 2],
    /// Start address of the two ring halves of every channel that has a two-descriptor ring.
    rings: [Option<[Desc; 2]>; 8],
}

/// One strip: tone chip and transmit channel to FX receive channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pair {
    chip: usize,
    tx: usize,
    rx: usize,
    /// Level row of the strip (receive block).
    row: usize,
}

/// The DMA wire of one engine.
pub struct SportWire {
    chips: Vec<Chip>,
    pairs: Vec<Pair>,
    /// `(node, chip, channel, selector word)`.
    selectors: Vec<(usize, usize, usize, u32)>,
    period: u64,
}

/// The two-descriptor ring that starts at `first`.
fn ring(table: &[Desc], first: u32) -> Option<[Desc; 2]> {
    let a = *table.iter().find(|d| d.at == first)?;
    let b = *table.iter().find(|d| d.at == a.next)?;
    (b.next == a.at).then_some([a, b])
}

/// Whether the two halves of `ring` are the two halves in `want`, in either order.
fn covers(ring: &[Desc; 2], want: [Vec<(usize, u32)>; 2]) -> bool {
    let got = [ring[0].words(), ring[1].words()];
    got == want || (got[0] == want[1] && got[1] == want[0])
}

impl SportWire {
    /// Programs the three chips' channels from their core 1 registers. `names` are the node names
    /// of `nodes`; `l2` the descriptor images; `links` the strips of the plan.
    pub(super) fn new(
        nodes: &mut [Box<dyn BusNode>],
        names: &[String],
        l2: &L2Images,
        links: &[Link],
    ) -> Result<Self, String> {
        let at = |n: &str| names.iter().position(|x| x == n);
        let mut chips = Vec::new();
        for (k, image) in l2.iter().enumerate() {
            let cores = [at(CHIPS[k][0]), at(CHIPS[k][1])];
            let core1 = cores[0]
                .and_then(|n| nodes[n].core_mut())
                .ok_or_else(|| format!("the DMA wire needs the {} core", CHIPS[k][0]))?;
            let regs: Vec<(u32, u32)> = (0..8)
                .map(|n| {
                    let base = SPORT0A + 0x80 * n;
                    let read = |c: &mut nord_sharc::core::Core, a| c.dm_read(a).unwrap_or(0);
                    (read(core1, base), read(core1, base + CFG))
                })
                .collect();
            let mut dma = Sc57x::new(0);
            for (i, w) in image.as_chunks::<4>().0.iter().enumerate() {
                let v = u32::from_le_bytes(*w);
                if v != 0 {
                    dma.l2.write32(desc::L2_BASE + 4 * i as u32, v);
                }
            }
            let table = desc::parse(image);
            let mut rings = [None; 8];
            let mut mem = Mem { nodes, cores };
            for (n, &(next, cfg)) in regs.iter().enumerate() {
                if cfg & 1 == 0 {
                    continue;
                }
                let base = SPORT0A + 0x80 * n as u32;
                dma.write(base, next, &mut mem);
                dma.write(base + CFG, cfg, &mut mem);
                rings[n] = ring(&table, next);
            }
            dma.enable_sport_dma();
            chips.push(Chip { dma, cores, rings });
        }
        let pairs = links
            .iter()
            .map(|l| {
                let (chip, core) = match l.source {
                    "org1" => (ORG, 0),
                    "org2" => (ORG, 1),
                    _ => (PNO, 1),
                };
                let tx = [0, 1].map(|h| l.tx[h].iter().map(|&w| (core, w)).collect());
                let rx = [l.rx[0].words.clone(), l.rx[1].words.clone()];
                let find = |k: usize, receive: bool, want: &[Vec<(usize, u32)>; 2]| {
                    chips[k]
                        .rings
                        .iter()
                        .position(|r| {
                            r.is_some_and(|r| {
                                r[0].is_receive() == receive && covers(&r, want.clone())
                            })
                        })
                        .ok_or_else(|| {
                            format!("{}: no enabled SPORT channel holds its ring", l.source)
                        })
                };
                Ok(Pair {
                    chip,
                    tx: find(chip, false, &tx)?,
                    rx: find(FX, true, &rx)?,
                    row: l.block.min(2),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut selectors = Vec::new();
        for (name, chip, channel, word) in SELECTORS {
            let Some(node) = at(name) else { continue };
            if chips[chip].rings[channel].is_none() {
                return Err(format!("{name}: SPORT channel {channel} has no ring"));
            }
            selectors.push((node, chip, channel, word));
        }
        Ok(Self {
            chips,
            pairs,
            selectors,
            period: 0,
        })
    }

    /// The nodes whose half-selector word the wire writes.
    pub(super) fn selected(&self) -> impl Iterator<Item = usize> + '_ {
        self.selectors.iter().map(|s| s.0)
    }

    /// Runs one period: the selector words name the half of the period before, then every strip
    /// moves its ring half of this period. `note` sees each word written to FX (row, core, value).
    pub(super) fn period(
        &mut self,
        nodes: &mut [Box<dyn BusNode>],
        mut note: impl FnMut(usize, usize, u32),
    ) {
        // the ring half the DMA moved in the period before (ping in period 0)
        let before = (self.period.wrapping_sub(1) & 1) as usize;
        for &(node, chip, channel, word) in &self.selectors {
            let Some(r) = self.chips[chip].rings[channel] else {
                continue;
            };
            if let Some(c) = nodes[node].core_mut() {
                let _ = c.dm_write(word, r[before].addr);
            }
        }
        // the transmit side: one unit of every tone channel
        for chip in &mut self.chips[PNO..] {
            let mut mem = Mem {
                nodes,
                cores: chip.cores,
            };
            chip.dma.sport_clock(&mut mem);
        }
        let mut moved = Vec::new();
        for p in &self.pairs {
            let words = std::mem::take(&mut self.chips[p.chip].dma.sports[p.tx].tx);
            moved.push((*p, words));
        }
        for chip in &mut self.chips[PNO..] {
            chip.dma.sports.iter_mut().for_each(|s| s.tx.clear());
        }
        for (p, words) in &moved {
            // the receive descriptor alternates the two FX cores word by word
            for (k, &v) in words.iter().enumerate() {
                note(p.row, k & 1, v);
            }
            self.chips[FX].dma.sports[p.rx].rx.extend(words.iter());
        }
        let fx = &mut self.chips[FX];
        let mut mem = Mem {
            nodes,
            cores: fx.cores,
        };
        fx.dma.sport_clock(&mut mem);
        fx.dma.sports.iter_mut().for_each(|s| s.tx.clear());
        self.period += 1;
    }
}

/// The word address in FX core 1 memory that FX core 2's global pointer names.
pub(super) fn fx1_word(pointer: u32) -> u32 {
    pointer.wrapping_sub(CORE1_GLOBAL)
}

#[cfg(test)]
mod tests {
    use super::super::desc::tests::{l2_with, rx};
    use super::*;

    #[test]
    fn a_ring_closes_after_two_descriptors_and_matches_in_either_order() {
        let (a, b) = (0x2000_4000, 0x2000_401C);
        let table = desc::parse(&l2_with(&[&rx(b, 0x2800_0100), &rx(a, 0x2800_0900)]));
        let r = ring(&table, b).unwrap();
        assert_eq!((r[0].at, r[1].at), (b, a));
        assert!(covers(&r, [r[1].words(), r[0].words()]));
        assert!(!covers(&r, [r[0].words(), r[0].words()]));
        assert!(ring(&table, 0x2000_4100).is_none());
        let open = desc::parse(&l2_with(&[&rx(b, 0x2800_0100), &rx(b, 0x2800_0900)]));
        assert!(ring(&open, a).is_none());
    }

    struct Chip(nord_sharc::core::Core);
    impl BusNode for Chip {
        fn in_frames(&self) -> usize {
            0
        }
        fn run_pass(&mut self, _: &[[f32; 2]]) -> Result<Vec<[f32; 2]>, String> {
            Ok(Vec::new())
        }
        fn core_mut(&mut self) -> Option<&mut nord_sharc::core::Core> {
            Some(&mut self.0)
        }
    }

    /// List flow, 32 bit, `NDSIZE` words after `next`.
    fn cfg(receive: bool, two_d: bool) -> u32 {
        let nd = if two_d { 6 } else { 4 };
        1 | u32::from(receive) << 1 | 2 << 4 | 2 << 8 | 4 << 12 | nd << 16 | u32::from(two_d) << 26
    }

    const TABLE: u32 = 0x2000_4000;
    /// Byte address of `DM(word)` of core 1 or 2 (0 or 1).
    fn byte(core: u32, word: u32) -> u32 {
        0x2800_0000 + core * 0x80_0000 + 4 * word
    }

    /// `(channel, receive, halves as (core, word))`.
    type Ring = (u32, bool, [(u32, u32); 2]);
    /// `(channel, DSCPTR_NXT, CFG)`.
    type Write = (u32, u32, u32);

    /// An L2 image with one two half ring per entry: a transmit half is 4 words of one core, a
    /// receive half 2 words split over both cores (2 x 2). Returns the image and the register
    /// writes.
    fn chip_l2(rings: &[Ring]) -> (Vec<u8>, Vec<Write>) {
        let (mut descs, mut regs) = (Vec::new(), Vec::new());
        let mut at = TABLE;
        for &(channel, receive, halves) in rings {
            let size = if receive { 28 } else { 20 };
            regs.push((channel, at, cfg(receive, receive)));
            for (h, (core, word)) in halves.into_iter().enumerate() {
                let next = if h == 0 { at + size } else { at };
                let start = byte(core, word);
                descs.push(if receive {
                    let skip = 0x80_0000u32;
                    vec![
                        next,
                        start,
                        cfg(true, true),
                        2,
                        skip,
                        2,
                        4u32.wrapping_sub(skip),
                    ]
                } else {
                    vec![next, start, cfg(false, false), 4, 4]
                });
            }
            at += 2 * size;
        }
        let refs: Vec<&[u32]> = descs.iter().map(Vec::as_slice).collect();
        (l2_with(&refs), regs)
    }

    #[test]
    fn a_period_moves_the_strip_halves_in_turn_and_names_the_half_before() {
        // pno2 transmits from core 2, FX receives split over its two cores
        let (pno_l2, pno_regs) = chip_l2(&[
            (1, true, [(1, 0x50), (1, 0x60)]),
            (6, false, [(1, 0x100), (1, 0x200)]),
        ]);
        let (org_l2, org_regs) = chip_l2(&[(2, true, [(0, 0x70), (0, 0x80)])]);
        let (fx_l2, fx_regs) = chip_l2(&[(4, true, [(0, 0x300), (0, 0x400)])]);
        let names: Vec<String> = ["fx1", "fx2", "pno1", "pno2", "org1"]
            .map(String::from)
            .into();
        let mut nodes: Vec<Box<dyn BusNode>> = names
            .iter()
            .map(|_| Box::new(Chip(nord_sharc::core::Core::new(&[]))) as Box<dyn BusNode>)
            .collect();
        for (node, regs) in [(0, &fx_regs), (2, &pno_regs), (4, &org_regs)] {
            let c = nodes[node].core_mut().unwrap();
            for &(channel, next, cfg) in regs {
                c.dm_write(SPORT0A + 0x80 * channel, next).unwrap();
                c.dm_write(SPORT0A + 0x80 * channel + CFG, cfg).unwrap();
            }
        }
        for (h, base) in [0x100, 0x200].into_iter().enumerate() {
            for k in 0..4 {
                let v = 10 * (h as u32 + 1) + k;
                nodes[3].core_mut().unwrap().dm_write(base + k, v).unwrap();
            }
        }
        let rx = |base: u32| {
            (0..2)
                .flat_map(|y| [(0, base + y), (1, base + y)])
                .collect()
        };
        let links = [Link {
            source: "pno2",
            block: 2,
            tx: [0x100, 0x200].map(|b| (b..b + 4).collect()),
            rx: [0x300, 0x400].map(|base| super::super::plan::RxHalf {
                base,
                words: rx(base),
            }),
        }];
        let l2 = [fx_l2, pno_l2, org_l2];
        let mut wire = SportWire::new(&mut nodes, &names, &l2, &links).unwrap();
        assert_eq!(wire.selected().collect::<Vec<_>>(), [2, 3, 4, 0, 1]);
        let dm = |nodes: &mut [Box<dyn BusNode>], n: usize, a: u32| {
            nodes[n].core_mut().unwrap().dm_read(a).unwrap()
        };
        let mut seen = Vec::new();
        for period in 0..3u32 {
            wire.period(&mut nodes, |row, _, _| seen.push(row));
            let (half, before) = (period & 1, (period + 1) & 1);
            let base = 0x300 + 0x100 * half;
            let v = 10 * (half + 1);
            assert_eq!(
                dm(&mut nodes, 0, base),
                v,
                "period {period}: core 1 even words"
            );
            assert_eq!(dm(&mut nodes, 1, base), v + 1, "core 2 odd words");
            assert_eq!(dm(&mut nodes, 0, base + 1), v + 2);
            assert_eq!(
                dm(&mut nodes, 3, 0xB_2EF3),
                byte(1, [0x50, 0x60][before as usize])
            );
            assert_eq!(
                dm(&mut nodes, 0, 0xC_0450),
                byte(0, [0x300, 0x400][before as usize])
            );
        }
        assert_eq!(seen, [2; 12]);

        let missing = [fx_l2_without_rings(), l2[1].clone(), l2[2].clone()];
        let err = SportWire::new(&mut nodes, &names, &missing, &links)
            .err()
            .unwrap();
        assert!(err.contains("holds its ring"), "{err}");
    }

    fn fx_l2_without_rings() -> Vec<u8> {
        l2_with(&[])
    }

    #[test]
    fn a_pointer_of_core_two_names_a_word_of_core_one() {
        assert_eq!(fx1_word(0x0A0B_00C8), 0xB_00C8);
    }
}
