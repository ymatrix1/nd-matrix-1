//! Opt-in: tell the ARM which SY voices the DSP reports idle (`LleEngine::set_sy_voice_free`).
//!
//! The ARM asks the SY which of its voices are idle (`DM(0x92196..7)`, VERIFIED:
//! `python tools/check_sy_return.py`). The engine answers from a model driven by the ARM's own
//! state messages (`nord_arm::machine::dsp_return`), so a voice that the DSP ends itself (a
//! sample that runs out) stays busy for the ARM. With this switch, the live mask of the SY node
//! is read after each tick and every bit that went from 0 to 1 marks that voice idle in the
//! model. Every such edge is passed on, whatever ended the voice, including a release the ARM
//! asked for; marking a voice the model already holds idle changes nothing.
//!
//! ASSUMED (the rising edge rule, D1456): a level copy would free a voice the ARM has just
//! prepared, which still reads 1 until the DSP processes the message. It is a model choice with
//! no hardware counterpart; a freed sample voice observed on real images would test it.
//!
//! Limits: one tick (41.67 us) of extra latency; a voice that is prepared and ends between two
//! reads shows no edge and stays busy. The release mask is not read (the ARM polls it inside the
//! tick that sends PREPARE, before the DSP runs). Default off; no digest changes while off.

use crate::arm::ArmHost;
use crate::engine::{LleEngine, SY_COMM};
use nord_arm::machine::dsp_return::IDLE_MASK;

/// Node name of the SY chip (`load::SLOTS`).
const SY_NODE: &str = "sy";

/// The last live mask and the number of rising idle bits so far.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SyVoiceFree {
    node: usize,
    last: Option<u64>,
    edges: u64,
}

/// One read of the live mask: the bits that went from busy to idle since `last`, which it
/// updates. An all zero mask before the first non zero one is the SY not having built it yet, so
/// it is no baseline and the first build frees nothing.
fn freed(last: &mut Option<u64>, now: u64) -> u64 {
    if last.is_none() && now == 0 {
        return 0;
    }
    last.replace(now).map_or(0, |was| now & !was)
}

impl<A: ArmHost> LleEngine<A> {
    /// Turns the switch on. Fails without a `sy` core node or without an SY route.
    pub fn set_sy_voice_free(&mut self) -> Result<(), String> {
        let node = self
            .node_names()
            .iter()
            .position(|n| n == SY_NODE)
            .ok_or_else(|| format!("SY voice free: no chip {SY_NODE:?} (comm {SY_COMM})"))?;
        if self.bus.nodes_mut()[node].core_mut().is_none() {
            return Err(format!("SY voice free: {SY_NODE:?} is not a core node"));
        }
        self.sy_voice_free = Some(SyVoiceFree {
            node,
            ..SyVoiceFree::default()
        });
        Ok(())
    }

    /// Idle bits seen rising since the switch was turned on (0 while it is off). An edge is a
    /// voice the DSP reports idle again, not proof that the ARM did not already know.
    pub fn sy_idle_edges(&self) -> u64 {
        self.sy_voice_free.map_or(0, |s| s.edges)
    }

    /// The last mask read; `None` while the switch is off or the SY has not built it.
    pub fn sy_idle_mask(&self) -> Option<u64> {
        self.sy_voice_free.and_then(|s| s.last)
    }

    /// Reads the live mask and passes the new idle voices to the ARM (after each tick's passes).
    pub(crate) fn forward_sy_voice_free(&mut self) {
        let Some(mut s) = self.sy_voice_free else {
            return;
        };
        let Some(c) = self.bus.nodes_mut()[s.node].core_mut() else {
            return;
        };
        let word = |dm| u64::from(c.dm_peek(dm).unwrap_or(0));
        let now = word(IDLE_MASK) | word(IDLE_MASK + 1) << 32;
        let bits = freed(&mut s.last, now);
        if bits != 0 {
            s.edges += u64::from(bits.count_ones());
            self.arm.free_sy_voices(bits);
        }
        self.sy_voice_free = Some(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_alias::tests::two_chips;
    use crate::engine::{ChipNode, Precision};
    use crate::fake_arm::FakeArm;
    use nord_sharc::core::Core;
    use nord_sharc::runner::audio_bus::{Dest, Route};
    use nord_sharc::runner::audio_bus_node::{CoreNode, OutTap};
    use nord_sharc::runner::pass::PassConfig;
    use nord_sharc::runner::pass_sched::{Engine, PassJob};

    #[test]
    fn only_a_bit_that_rises_after_the_first_built_mask_frees_a_voice() {
        let mut last = None;
        assert_eq!(freed(&mut last, 0), 0);
        assert_eq!(freed(&mut last, 0b1111), 0, "the first build");
        assert_eq!(
            freed(&mut last, 0b1111),
            0,
            "a stale idle bit frees nothing"
        );
        assert_eq!(freed(&mut last, 0b1101), 0);
        assert_eq!(freed(&mut last, 0b1111), 0b0010);
        assert_eq!(freed(&mut last, 0), 0);
        assert_eq!(freed(&mut last, 0b1), 0b1, "all busy is a real state");
    }

    #[test]
    fn the_switch_needs_an_sy_node_and_off_reads_nothing() {
        let mut e = two_chips();
        assert!(e.set_sy_voice_free().is_err());
        e.forward_sy_voice_free();
        assert_eq!((e.sy_idle_edges(), e.sy_idle_mask()), (0, None));
    }

    /// An engine with one core node called `sy`, whose program only polls.
    fn sy_engine() -> LleEngine<FakeArm> {
        let mut data = vec![0u8; 0x24_0000];
        for p in [0x9004u16, 0x0000, 0x06be, 0x0012, 0x0000] {
            data.extend_from_slice(&p.to_le_bytes());
        }
        let mut core = Core::new(&data);
        core.pc = 0x12_0000;
        core.i[0] = 0xB_00E2;
        let job = PassJob {
            name: SY_NODE.into(),
            core,
            cfg: PassConfig {
                trigger: 0xB_00E2,
                idle_pc: 0x12_0002,
                max_steps: 100,
                irq: None,
            },
            msgs: Vec::new(),
            msg_base: 0,
            ping_pong: None,
            fx: None,
            isr: None,
            engine: Engine::Interp,
        };
        let chip = ChipNode {
            comm: SY_COMM,
            core: 0,
            name: SY_NODE.into(),
            node: Box::new(CoreNode::new(
                job,
                None,
                OutTap::Lane { set: 2, pair: 0 },
                1,
            )),
        };
        let routes = vec![Route {
            from: 0,
            to: Dest::Host,
            gain: 1.0,
        }];
        LleEngine::new(FakeArm::default(), vec![chip], routes, Precision::Exact).unwrap()
    }

    #[test]
    fn a_step_reads_both_mask_words_of_the_sy_node_and_tells_the_arm_the_rising_bits() {
        let mut e = sy_engine();
        e.set_sy_voice_free().unwrap();
        let step = |e: &mut LleEngine<FakeArm>, lo: u32, hi: u32| {
            let c = e.bus.nodes_mut()[0].core_mut().unwrap();
            c.dm_write(IDLE_MASK, lo).unwrap();
            c.dm_write(IDLE_MASK + 1, hi).unwrap();
            e.step().unwrap();
        };
        step(&mut e, 0, 0);
        step(&mut e, 0xFFFF_FFFF, 0x00FF_FFFF);
        assert!(e.arm.freed.is_empty(), "the first build frees nothing");
        step(&mut e, 0xFFFF_FFFD, 0x00FF_FEFF);
        assert!(e.arm.freed.is_empty(), "a voice going busy frees nothing");
        step(&mut e, 0xFFFF_FFFF, 0x00FF_FFFF);
        assert_eq!(e.arm.freed, [0b10 | 1 << 40]);
        assert_eq!(e.sy_idle_edges(), 2);
        assert_eq!(e.sy_idle_mask(), Some(0x00FF_FFFF_FFFF_FFFF));
    }
}
