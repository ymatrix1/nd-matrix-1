//! What the routing hook reaches in each call, so the bus may run the other passes side by side
//! ([`nord_sharc::runner::audio_bus::PassHook`]).
use super::Hook;

/// The bit of node `n` in a hook mask; a node past bit 63 cannot be named, so all of them.
fn node_bit(n: usize) -> u64 {
    u32::try_from(n)
        .ok()
        .and_then(|n| 1u64.checked_shl(n))
        .unwrap_or(u64::MAX)
}

impl Hook {
    /// The SY frame a synth core is fed, and at FX core 1 everything delivered to the FX cores:
    /// the SMP units and the words each wire kept in its `after`.
    pub(super) fn reads_before(&self, node: usize) -> u64 {
        let mut mask = 0;
        if let Some(sy) = &self.sy {
            if sy.rings.iter().any(|r| r.0 == node) {
                mask |= node_bit(sy.sy);
            }
        }
        if self.fx[0] == Some(node) && !self.wires.is_empty() {
            let smp = self.smp.as_ref().map(|s| s.smp);
            mask |= self
                .wires
                .iter()
                .map(|w| w.node)
                .chain(smp)
                .chain(self.fx[1])
                .fold(0, |m, n| m | node_bit(n));
        }
        mask
    }

    /// The window writes into PNO core 2 and FX core 2's return into FX core 1.
    pub(super) fn writes_after(&self, node: usize) -> u64 {
        let mut mask = 0;
        if let Some((from, to)) = self.alias {
            if node == from {
                mask |= node_bit(to);
                if self.pno_to_org {
                    for dst in self.org.into_iter().flatten() {
                        mask |= node_bit(dst);
                    }
                }
            }
        }
        if let [Some(fx1), Some(fx2)] = self.fx {
            if node == fx2 {
                mask |= node_bit(fx1);
            }
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::super::smp::{Slots, SmpFeed};
    use super::super::sy::{self, Ring, SyFeed};
    use super::super::tests::plan;
    use super::super::{Levels, Wire};
    use super::*;
    use nord_sharc::runner::audio_bus::PassHook;

    /// Every term of the FX core 1 line: each wire source, the SMP and FX core 2.
    #[test]
    fn fx_core_1_waits_for_every_chip_it_is_fed_from() {
        const NAMES: [&str; 4] = ["pno1", "pno2", "org1", "org2"];
        let wires: Vec<Wire> = plan()
            .links
            .into_iter()
            .map(|link| Wire {
                node: NAMES.iter().position(|&n| n == link.source).unwrap(),
                row: 0,
                seen: Default::default(),
                newest: 0,
                organ: 0,
                voice_half: 0,
                passes: Default::default(),
                now: Vec::new(),
                words: Vec::new(),
                link,
            })
            .collect();
        let sources = wires.iter().fold(0, |m, w| m | 1 << w.node);
        assert_ne!(sources, 0);
        let hook = Hook {
            wires,
            sy: None,
            smp: Some(SmpFeed {
                smp: 5,
                slots: Slots([[0; 2]; 2]),
                pending: Vec::new(),
            }),
            alias: None,
            org: [None, None],
            pno_to_org: false,
            fx: [Some(6), Some(7)],
            levels: Levels::default(),
            fw_rate: false,
            dma: None,
            last: None,
            window: Vec::new(),
        };
        // through the trait, so a hook that stops declaring (all nodes) fails too
        assert_eq!(hook.before_touches(6), sources | 1 << 5 | 1 << 7);
        assert_eq!(hook.before_touches(7), 0);
        assert_eq!(hook.after_writes(6), 0);
    }

    /// Node order of the engine: pno1 0, pno2 1, org1 2, org2 3, sy 4, smp 5, fx1 6, fx2 7.
    #[test]
    fn the_hook_names_what_each_call_reaches() {
        let ring = |dest: usize| {
            let (dest, ..) = sy::CONSUMERS[dest];
            Ring {
                dest,
                pair: 0,
                halves: Default::default(),
            }
        };
        let hook = Hook {
            wires: Vec::new(),
            sy: Some(SyFeed {
                sy: 4,
                rings: vec![(1, ring(0))],
            }),
            smp: None,
            alias: Some((0, 1)),
            org: [None, None],
            pno_to_org: false,
            fx: [Some(6), Some(7)],
            levels: Levels::default(),
            fw_rate: false,
            dma: None,
            last: None,
            window: Vec::new(),
        };
        assert_eq!(hook.reads_before(1), 1 << 4, "the SY frame");
        assert_eq!(hook.reads_before(6), 0, "no wires, nothing delivered");
        assert_eq!(hook.writes_after(0), 1 << 1, "the window writes");
        assert_eq!(hook.writes_after(7), 1 << 6, "the FX2 return");
        assert_eq!(hook.writes_after(4), 0);
        assert_eq!((node_bit(3), node_bit(64)), (8, u64::MAX));
    }
}
