//! The FX chip's one FIR0 accelerator, shared by both SHARC cores. `lle_engine_run` runs it by
//! default when both FX cores are loaded (`NS4_LLE_FX_FIR=0` opts out); `lle_golden` only with
//! `NS4_LLE_FX_FIR=1`, so that its pins do not move.
//!
//! The synth cabinets compute the older half of their 130 taps on it
//! (`docs/research/fx-synth-cabinet.md`). Core 1 writes `FIR0_CHNPTR` once, with the head of its own
//! six TCBs; every eighth pass core 2 writes `FIR0_CTL1 = 0x117`, twelve channels. Each core's last
//! TCB points at the other core's head (they exchange the two words through the core window at
//! init), so one kick runs core 1's six, then core 2's six, and returns to the head. The engine's
//! chips have private memories and their own peripherals, so core 2's kick is recorded and run here,
//! after its pass, over both memories.
//!
//! VERIFIED: the values, from the listing of the FX images (`sharc-disasm core1_sram.bin 0x242462
//! 0x2424c0`, `core2_sram.bin 0x242420 0x242450`) and their static `DM(0xB0D15)` words.
//! ASSUMED: the chain finishes before the next pass of either core.
//!
//! Check: `the_fx_images_hold_the_fir_chain_heads_and_core_2_reads_core_1s_counter`.

use crate::arm::ArmHost;
use crate::engine::LleEngine;
use nord_sharc::core::periph::fir_accel::{CHNPTR, DMA_BASE};
use nord_sharc::core::periph::Bus;
use nord_sharc::core::Core;
use nord_sharc::runner::audio_bus::{BusNode, PassHook};

/// The variable of the shared FIR0.
pub const ENV: &str = "NS4_LLE_FX_FIR";

/// Whether a value of [`ENV`] leaves the shared FIR0 on for `lle_engine_run`: on unless it is
/// `0`, `false` or `off`.
pub fn enabled(value: Option<&str>) -> bool {
    !matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("0" | "false" | "off")
    )
}

/// The fingerprint part of a run with `ENV` set to `value`: none when it is off, so that pins made
/// with and without the model are not compared with each other.
pub fn fingerprint_tag(value: Option<&str>) -> Option<&'static [u8]> {
    value
        .is_some_and(|v| !v.trim().is_empty() && enabled(Some(v)))
        .then_some(b"fx fir0 shared")
}

/// VERIFIED (core 1 `0x2424AA`): the chain head core 1 writes to `FIR0_CHNPTR`.
/// Check: `the_fx_images_hold_the_fir_chain_heads_and_core_2_reads_core_1s_counter`.
pub(crate) const HEAD_CORE1: u32 = DMA_BASE | 0x0B_08F4;
/// The same TCB of core 2, in the DMA view core 2 publishes (its static `DM(0xB0D15)`).
pub(crate) const HEAD_CORE2: u32 = DMA_BASE | 0x2B_08F4;
/// DM word of the last TCB's chain pointer on either core.
const LINK: u32 = 0x0B_0D15;
/// VERIFIED (core 2 `0x2425CC..0x2425EE`): core 2 kicks only while its pass counter minus one equals
/// the low bits of core 1's, read through the core window at this byte address...
/// Check: `the_fx_images_hold_the_fir_chain_heads_and_core_2_reads_core_1s_counter`.
pub(crate) const PEER_COUNT: u32 = 0x282C_0504;
/// ...which is this DM word of core 1 (`0x282C0000 + 4o` is `DM(0xB0000 + o)`).
pub(crate) const PASS_COUNT: u32 = 0x0B_0141;
/// The bit of a DMA word address that selects core 2's memory (`0x0A2x_xxxx` against `0x0A0x_xxxx`).
const CORE2: u32 = 0x20_0000;

/// Both cores' data memories behind one DMA address space.
struct Pair<'a> {
    one: &'a mut dyn Bus,
    two: &'a mut dyn Bus,
}

impl Bus for Pair<'_> {
    fn read32(&mut self, addr: u32) -> u32 {
        if addr & CORE2 != 0 {
            self.two.read32(addr & !CORE2)
        } else {
            self.one.read32(addr)
        }
    }

    fn write32(&mut self, addr: u32, v: u32) {
        if addr & CORE2 != 0 {
            self.two.write32(addr & !CORE2, v);
        } else {
            self.one.write32(addr, v);
        }
    }
}

struct Dm<'a>(&'a mut Core);

impl Bus for Dm<'_> {
    fn read32(&mut self, addr: u32) -> u32 {
        self.0.dm_read(addr).unwrap_or(0)
    }

    fn write32(&mut self, addr: u32, v: u32) {
        let _ = self.0.dm_write(addr, v);
    }
}

/// Runs a kick of core 2 over both cores. Returns the channel count, `None` without a kick.
fn run_kick(one: &mut Core, two: &mut Core) -> Option<u32> {
    let channels = two.fir_accel()?.take_kick()?;
    // the pointer exchange of init, which needs the core window the chips do not share
    let _ = one.dm_write(LINK, HEAD_CORE2);
    let _ = two.dm_write(LINK, HEAD_CORE1);
    let mut accel = std::mem::take(one.fir_accel()?);
    accel.run_chain(
        channels,
        &mut Pair {
            one: &mut Dm(one),
            two: &mut Dm(two),
        },
    );
    *one.fir_accel()? = accel;
    Some(channels)
}

/// Prepares one FX core: its accelerator on (if it was not) and deferred.
fn defer(core: &mut Core, head: Option<u32>) {
    if core.fir_accel().is_none() {
        core.enable_fir_accel();
        // core 1's write of the head happened at boot, before the model was there
        if let Some(head) = head {
            if let Some(mut f) = core.fir_accel().map(std::mem::take) {
                f.write(CHNPTR, head, &mut Dm(core));
                if let Some(slot) = core.fir_accel() {
                    *slot = f;
                }
            }
        }
    }
    if let Some(f) = core.fir_accel() {
        f.deferred = true;
    }
}

struct Hook {
    fx1: usize,
    fx2: usize,
}

/// Shows core 2 core 1's counter, with its own copy set so that its wait
/// (`peer & 7 == own - 1`) ends on this pass; it then kicks on the passes core 1 does (count 8).
fn hand_over(one: &mut Core, two: &mut Core) {
    let count = one.dm_read(PASS_COUNT).unwrap_or(0);
    two.preset_device(PEER_COUNT, count);
    let _ = two.dm_write(PASS_COUNT, (count & 7) + 1);
}

/// The two FX cores of `nodes`, core 1 first.
fn pair(nodes: &mut [Box<dyn BusNode>], fx1: usize, fx2: usize) -> Option<(&mut Core, &mut Core)> {
    if fx1 == fx2 || fx1.max(fx2) >= nodes.len() {
        return None;
    }
    let (low, high) = nodes.split_at_mut(fx1.max(fx2));
    let (a, b) = (&mut low[fx1.min(fx2)], &mut high[0]);
    let (one, two) = if fx1 < fx2 { (a, b) } else { (b, a) };
    Some((one.core_mut()?, two.core_mut()?))
}

/// The other core of the pair, as a node bit, when the hook runs at node `i`.
fn partner(i: usize, fx1: usize, fx2: usize) -> u64 {
    match i == fx2 {
        true => 1u64.checked_shl(fx1 as u32).unwrap_or(u64::MAX),
        false => 0,
    }
}

impl PassHook for Hook {
    // the hook acts around FX core 2 alone, so other passes may run side by side
    fn before_touches(&self, i: usize) -> u64 {
        partner(i, self.fx1, self.fx2)
    }

    fn after_writes(&self, i: usize) -> u64 {
        partner(i, self.fx1, self.fx2)
    }

    fn before(&mut self, i: usize, nodes: &mut [Box<dyn BusNode>]) {
        if i != self.fx2 {
            return;
        }
        if let Some((one, two)) = pair(nodes, self.fx1, self.fx2) {
            hand_over(one, two);
        }
    }

    fn after(&mut self, i: usize, nodes: &mut [Box<dyn BusNode>]) {
        if i != self.fx2 {
            return;
        }
        if let Some((one, two)) = pair(nodes, self.fx1, self.fx2) {
            run_kick(one, two);
        }
    }
}

impl<A: ArmHost> LleEngine<A> {
    /// `(chain runs, output samples)` of the shared FIR0, `None` without [`Self::set_fx_fir`].
    pub fn fx_fir_stats(&mut self) -> Option<(u32, u64)> {
        let at = self.node_names().iter().position(|n| n == "fx1")?;
        let f = self.bus.nodes_mut()[at].core_mut()?.fir_accel()?;
        Some((f.runs, f.outputs))
    }

    /// Shares one FIR0 between the chips named `fx1` and `fx2`.
    pub fn set_fx_fir(&mut self) -> Result<(), String> {
        let find = |n: &str| {
            self.node_names()
                .iter()
                .position(|x| x == n)
                .ok_or_else(|| format!("NS4_LLE_FX_FIR: no chip {n:?}"))
        };
        let (fx1, fx2) = (find("fx1")?, find("fx2")?);
        for (at, head) in [(fx1, Some(HEAD_CORE1)), (fx2, None)] {
            let core = self.bus.nodes_mut()[at].core_mut();
            defer(
                core.ok_or("NS4_LLE_FX_FIR: an FX chip without a core")?,
                head,
            );
        }
        // the stand-in counter never reaches the kick value: the hook presents core 1's own
        if !self.bus.nodes_mut()[fx2].set_fx_peer(false) {
            return Err("NS4_LLE_FX_FIR: fx2 has no pass drive".into());
        }
        self.bus.set_device_hook(Some(Box::new(Hook { fx1, fx2 })));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Mem(BTreeMap<u32, u32>);

    impl Bus for Mem {
        fn read32(&mut self, a: u32) -> u32 {
            self.0.get(&a).copied().unwrap_or(0)
        }
        fn write32(&mut self, a: u32, v: u32) {
            self.0.insert(a, v);
        }
    }

    #[test]
    fn the_pair_sends_the_core_2_view_to_core_2() {
        let (mut one, mut two) = (Mem::default(), Mem::default());
        let mut p = Pair {
            one: &mut one,
            two: &mut two,
        };
        p.write32(0x0B_0001, 1);
        p.write32(0x2B_0001, 2);
        p.write32(0x29_4030, 3);
        assert_eq!((p.read32(0x0B_0001), p.read32(0x2B_0001)), (1, 2));
        assert_eq!(one.0, BTreeMap::from([(0x0B_0001, 1)]));
        assert_eq!(two.0, BTreeMap::from([(0x0B_0001, 2), (0x09_4030, 3)]));
    }

    #[test]
    fn core_2_sees_core_1s_count_and_one_more_as_its_own() {
        let (mut one, mut two) = (Core::new(&[]), Core::new(&[]));
        one.dm_write(PASS_COUNT, 8).unwrap();
        hand_over(&mut one, &mut two);
        assert_eq!(two.dm_read(PEER_COUNT), Ok(8));
        assert_eq!(two.dm_read(PASS_COUNT), Ok(1));
        one.dm_write(PASS_COUNT, 3).unwrap();
        hand_over(&mut one, &mut two);
        assert_eq!(two.dm_read(PASS_COUNT), Ok(4));
    }

    #[test]
    fn the_model_is_on_unless_opted_out() {
        assert!(enabled(None) && enabled(Some("1")));
        assert!(!enabled(Some("0")) && !enabled(Some(" OFF ")) && !enabled(Some("false")));
    }

    #[test]
    fn only_fx_core_2_ties_the_pair_on_a_threaded_bus() {
        let hook = Hook { fx1: 6, fx2: 7 };
        assert_eq!((hook.before_touches(7), hook.after_writes(7)), (64, 64));
        assert_eq!((hook.before_touches(6), hook.after_writes(0)), (0, 0));
    }

    #[test]
    fn the_tag_marks_only_runs_with_the_model() {
        assert_eq!(fingerprint_tag(None), None);
        for off in ["0", "false", " Off ", ""] {
            assert_eq!(fingerprint_tag(Some(off)), None, "{off:?}");
        }
        assert!(fingerprint_tag(Some("1")).is_some());
    }

    /// A one tap, one window TCB with its top at `top`: each kick moves one sample times `gain`.
    fn tcb(core: &mut Core, top: u32, next: u32, view: u32, at: u32, gain: f32, input: &[f32]) {
        let (coef, out, inp) = (at, at + 0x10, at + 0x20);
        let dma = |a: u32| DMA_BASE | view | a;
        core.dm_write(coef, gain.to_bits()).unwrap();
        for (k, x) in input.iter().enumerate() {
            core.dm_write(inp + k as u32, x.to_bits()).unwrap();
        }
        let words = [
            next,
            1,
            1,
            dma(coef),
            dma(out),
            4,
            1,
            dma(out),
            dma(inp),
            4,
            1,
            dma(inp),
            0,
        ];
        for (k, w) in words.into_iter().enumerate() {
            core.dm_write(top - 12 + k as u32, w).unwrap();
        }
    }

    #[test]
    fn a_kick_of_core_2_walks_core_1_then_core_2_and_returns_to_the_head() {
        let (mut one, mut two) = (Core::new(&[]), Core::new(&[]));
        defer(&mut one, None);
        defer(&mut two, None);
        let mut f = std::mem::take(one.fir_accel().unwrap());
        f.write(CHNPTR, HEAD_CORE1, &mut Dm(&mut one));
        *one.fir_accel().unwrap() = f;
        // two TCBs per core; the second one's chain word is the LINK the kick writes
        let (first, last) = (HEAD_CORE1 & 0xF_FFFF, LINK + 12);
        let input = [1.0, 2.0, 3.0, 4.0];
        let inputs = |k: f32| input.map(|x| x * k);
        let next = DMA_BASE | last;
        tcb(&mut one, first, next, 0, 0x0B_1000, 2.0, &inputs(1.0));
        tcb(&mut one, last, 0, 0, 0x0B_1100, 3.0, &inputs(10.0));
        let next = DMA_BASE | CORE2 | last;
        tcb(&mut two, first, next, CORE2, 0x0B_1000, 5.0, &inputs(100.0));
        tcb(&mut two, last, 0, CORE2, 0x0B_1100, 7.0, &inputs(1000.0));

        for kick in 0..2u32 {
            two.dm_write(nord_sharc::core::periph::fir_accel::CTL1, 0x107)
                .unwrap();
            assert_eq!(run_kick(&mut one, &mut two), Some(4));
            let x = input[kick as usize];
            let got = [
                one.dm_read(0x0B_1010 + kick).unwrap(),
                one.dm_read(0x0B_1110 + kick).unwrap(),
                two.dm_read(0x0B_1010 + kick).unwrap(),
                two.dm_read(0x0B_1110 + kick).unwrap(),
            ];
            let want = [x * 2.0, x * 30.0, x * 500.0, x * 7000.0];
            assert_eq!(got.map(f32::from_bits), want);
            assert_eq!(one.fir_accel().unwrap().read(CHNPTR), HEAD_CORE1);
        }
        // the saved input index moved by one sample per kick, in the owner's view
        assert_eq!(one.dm_read(first - 1), Ok(DMA_BASE | 0x0B_1022));
        assert_eq!(two.dm_read(last - 1), Ok(DMA_BASE | CORE2 | 0x0B_1122));
        assert_eq!(run_kick(&mut one, &mut two), None);
    }

    #[test]
    fn an_engine_without_fx_chips_refuses() {
        let mut e = LleEngine::new(
            crate::arm::FakeArm::default(),
            Vec::new(),
            Vec::new(),
            crate::engine::Precision::Exact,
        )
        .unwrap();
        assert!(e.set_fx_fir().unwrap_err().contains("fx1"));
        assert_eq!(e.fx_fir_stats(), None);
    }
}
