//! The delay memory of the piano and synth FX units, which the ARM's PRU0 moves
//! (`docs/research/fx-delay-pru.md`, `docs/research/lle-pru-delay.md`). `lle_engine_run` runs it
//! by default with the firmware FX routing at the firmware pass rate and a booted ARM;
//! `NS4_LLE_PRU_DELAY=0` opts out.
//!
//! Once per DSP frame (43,402 Hz, two frames a tone pass) the instrument moves two blocks over a
//! serial port:
//!
//! * the FX cores send 8 line words each (64 bytes), which EDMA writes into a 4 MB ring in ARM
//!   SDRAM;
//! * PRU0 reads two taps per unit from that ring and builds a 38 word frame, 19 words per core:
//!   12 synth tap words (3 units x A, B x 2 samples at twice the frame rate), 4 piano tap words,
//!   3 words of cross-fade weights.
//!
//! Here the PRU runs the program and the records the booted ARM wrote into PRU0 memory (read at
//! run time, never committed, D128); the ring is a buffer that stands for the EDMA.
//!
//! VERIFIED: the block sizes and the ring base (the EDMA parameter sets the ARM writes), the
//! frame layout (the program itself) and the DSP buffers (`lle_engine_run` probes and watches,
//! the receive and transmit descriptors;
//! `the_booted_arm_sets_up_the_pru_the_model_stands_for` and
//! `the_pru_buffers_are_the_fx_descriptors_and_line_pointers`). The frame rate of the PRU follows from its records
//! (a slot is one piano sample). ASSUMED: the order of the blocks against a pass, and that FX
//! core 2 reads its half from the start of its 21 word receive buffer.
//! Checked by `src/fw_values_dsp_tests.rs`, `pru/tests.rs`.

/// The interpreter, shared with the ARM harness's PRU1 (`nord_arm::pru`).
pub use nord_arm::pru as core;
mod ring;

use self::core::Pru;
use crate::arm::ArmHost;
use crate::engine::LleEngine;
use nord_sharc::core::Core;
use ring::Ring;

/// Environment switch of the path.
pub const ENV: &str = "NS4_LLE_PRU_DELAY";

/// Whether a value of [`ENV`] leaves the path on: on unless it is `0`, `false` or `off`.
pub fn enabled(value: Option<&str>) -> bool {
    !matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("0" | "false" | "off")
    )
}

/// VERIFIED (AM1808 map): PRU0 data and instruction RAM as the ARM writes them.
/// Checked by
/// `the_booted_arm_sets_up_the_pru_the_model_stands_for`.
pub(crate) const ARM_DATA: u32 = 0x01C3_0000;
pub(crate) const ARM_CODE: u32 = 0x01C3_8000;
/// VERIFIED: the program is 1,228 bytes on v1.66 (`tools/pru_delay.py extract`).
/// Checked by `src/fw_values_dsp_tests.rs`, `pru/tests.rs`.
pub(crate) const CODE_WORDS: u32 = 307;
/// VERIFIED (`tools/pru_delay.py`, `LOOP`): the loop head, one iteration per DSP frame.
/// Checked by `pru/tests.rs`.
const LOOP: u32 = 108;
/// Bytes of the ARM's header and the ten unit records; the program's own state follows.
const RECORD_BYTES: usize = 0x80;
const DRAM_BYTES: usize = 0x2000;
/// VERIFIED (EDMA sets 2, 126, 127): two linked 2 MB halves.
/// Checked by
/// `the_booted_arm_sets_up_the_pru_the_model_stands_for`.
pub(crate) const RING_BYTES: usize = 0x40_0000;
/// VERIFIED (EDMA sets 3, 124, 125): the frame the PRU builds.
/// Checked by
/// `the_booted_arm_sets_up_the_pru_the_model_stands_for`.
pub(crate) const FRAME_BYTES: usize = 152;
pub(crate) const HALF_WORDS: u32 = 19;
/// VERIFIED (EDMA): one 64 byte ring slot per frame, 8 words per FX core.
/// Checked by
/// `the_booted_arm_sets_up_the_pru_the_model_stands_for`.
pub(crate) const LINE_WORDS: u32 = 8;
/// The words one PRU iteration builds: one half per FX core.
type Frame = [u32; 2 * HALF_WORDS as usize];
/// ASSUMED: frames (1 s) the program runs when the ARM changes a unit record while no sound has
/// entered any delay. On the instrument a program is loaded long before a key, so an Analog
/// delay's glide (94 ms time constant, `fx-delay-pru.md` s3) has settled; in a harness that
/// recalls the program just before the note it would still be sweeping up from zero. A change
/// after a line word has been sent glides as the firmware does it.
const SETTLE_FRAMES: u32 = 43_402;
/// Address the program's constant table entry 0 (interrupt controller) is given here.
const INTC: u32 = 0x0002_0000;
/// VERIFIED (`tools/pru_delay.py`, `machine`): the event number the loop waits for, at
/// `INTC + 0x900`.
/// Checked by `pru/tests.rs`.
const EVENT: u32 = 7;

/// VERIFIED (`FX` L2 receive descriptors, `tests/fw_route_descriptors.rs`): the 19 word (core 1)
/// and 21 word (core 2) receive buffers of the two frames of a pass, ping and pong. Both ping and
/// pong are written; the DMA of the instrument writes one of them a pass.
/// Checked by
/// `the_pru_buffers_are_the_fx_descriptors_and_line_pointers`.
pub(crate) const TAP_BUFFERS: [[u32; 2]; 2] =
    [[0x000C_0270, 0x000B_00F0], [0x000C_0298, 0x000B_0118]];
/// VERIFIED (watch of `lle_engine_run`, FX core 1 `0x1212FE` and core 2 `0x1212CB`): the DM word
/// each core's delay routines take their write pointer from.
/// Checked by
/// `the_pru_buffers_are_the_fx_descriptors_and_line_pointers`.
pub(crate) const LINE_POINTER: [u32; 2] = [0x000C_0451, 0x000C_03D4];
/// VERIFIED (transmit descriptors): the first frame's line buffer, ping and pong; the second
/// frame's is [`SECOND_LINE`] words on.
/// Checked by
/// `the_pru_buffers_are_the_fx_descriptors_and_line_pointers`.
pub(crate) const LINE_BUFFERS: [u32; 2] = [0x000C_0180, 0x000B_0000];
pub(crate) const SECOND_LINE: u32 = 0x14;
/// VERIFIED (`the_booted_arm_sets_up_the_pru_the_model_stands_for`, v1.66 boot): the flag halfword of the ten unit records.
#[cfg(test)]
pub(crate) const UNIT_FLAGS: [u32; 10] = [128, 130, 132, 6, 7, 136, 138, 140, 14, 15];

/// The running PRU and its ring.
pub struct PruDelay {
    pru: Option<Pru>,
    mem: Ring,
    /// The FX chips, core 1 first.
    fx: [usize; 2],
    /// Ring offsets the line words of the two frames of the current pass go to.
    write: [u32; 2],
    /// The unit records of the last settling run, and whether any line word was nonzero yet.
    settled: Vec<u8>,
    heard: bool,
    /// Frames the PRU ran (telemetry).
    pub frames: u64,
}

fn words(mem: &[u8], at: usize) -> u32 {
    let mut w = [0; 4];
    w.copy_from_slice(&mem[at..at + 4]);
    u32::from_le_bytes(w)
}

impl PruDelay {
    fn new(fx: [usize; 2]) -> Self {
        Self {
            pru: None,
            mem: Ring::new(),
            fx,
            write: [0; 2],
            settled: Vec::new(),
            heard: false,
            frames: 0,
        }
    }

    /// Copies the ARM's header and records into the PRU data RAM; `false` while the ARM has not
    /// written them.
    fn records(&mut self, arm: &mut dyn FnMut(u32) -> Option<u32>) -> bool {
        for at in (0..RECORD_BYTES).step_by(4) {
            let Some(word) = arm(ARM_DATA + at as u32) else {
                return false;
            };
            self.mem.dram[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
        self.mem.base = words(&self.mem.dram, 0);
        self.mem.out = words(&self.mem.dram, 4);
        self.mem.base != 0
            && self.mem.out >= RECORD_BYTES as u32
            && self.mem.out as usize + 2 * FRAME_BYTES <= DRAM_BYTES
    }

    /// Runs the settling frames when the records changed and the ring has heard nothing.
    fn settle(&mut self) -> Result<(), String> {
        let records = &self.mem.dram[8..RECORD_BYTES];
        if self.heard || records == self.settled.as_slice() {
            return Ok(());
        }
        self.settled = records.to_vec();
        if let Some(pru) = &mut self.pru {
            for _ in 0..SETTLE_FRAMES {
                pru.run_to(LOOP, &mut self.mem)?;
            }
        }
        Ok(())
    }

    /// Loads the program and runs its own initialisation up to the loop head.
    fn start(&mut self, arm: &mut dyn FnMut(u32) -> Option<u32>) -> Result<(), String> {
        let code = (0..CODE_WORDS)
            .map(|i| arm(ARM_CODE + 4 * i))
            .collect::<Option<Vec<_>>>()
            .filter(|c| c.iter().any(|&w| w != 0))
            .ok_or_else(|| format!("{ENV}: the ARM wrote no PRU0 program"))?;
        let mut pru = Pru::new(code);
        pru.constants[0] = INTC;
        pru.constants[3] = 0;
        pru.events = 1 << 30;
        pru.run_to(LOOP, &mut self.mem)?;
        self.pru = Some(pru);
        Ok(())
    }

    /// One iteration: the frame `half` of this pass, as 38 words. `None` before the program runs.
    fn iterate(&mut self, half: usize) -> Result<Option<Frame>, String> {
        let Some(pru) = &mut self.pru else {
            return Ok(None);
        };
        // r14 is the program's ring offset of this frame
        self.write[half] = pru.regs[14] % RING_BYTES as u32;
        pru.run_to(LOOP, &mut self.mem)?;
        self.frames += 1;
        let at = self.mem.out as usize + self.mem.filled as usize * FRAME_BYTES;
        let frame = &self.mem.dram[at..at + FRAME_BYTES];
        Ok(Some(std::array::from_fn(|k| words(frame, 4 * k))))
    }

    /// Stores the line words FX core `core` sent for frame `half` into the slot of that frame.
    fn keep(&mut self, core: usize, half: usize, lines: &[u32]) {
        let at = (self.write[half] as usize + core * 4 * LINE_WORDS as usize) % RING_BYTES;
        self.heard |= lines.iter().any(|&w| w != 0);
        for (k, w) in lines.iter().enumerate().take(LINE_WORDS as usize) {
            self.mem.ring[at + 4 * k..at + 4 * k + 4].copy_from_slice(&w.to_le_bytes());
        }
    }
}

impl<A: ArmHost> LleEngine<A> {
    /// Moves the delay memory of the piano and synth FX units on the chips `fx1` and `fx2`. Needs
    /// the firmware FX routing at the firmware pass rate (one FX pass per tone pass).
    pub fn set_pru_delay(&mut self) -> Result<(), String> {
        let find = |n: &str| {
            self.node_names()
                .iter()
                .position(|x| x == n)
                .ok_or_else(|| format!("{ENV}: no chip {n:?}"))
        };
        let fx = [find("fx1")?, find("fx2")?];
        self.pru = Some(Box::new(PruDelay::new(fx)));
        Ok(())
    }

    /// Frames the PRU has run, `None` without [`Self::set_pru_delay`].
    pub fn pru_frames(&self) -> Option<u64> {
        self.pru.as_ref().map(|p| p.frames)
    }

    fn fx_core(&mut self, at: usize) -> Result<&mut Core, String> {
        self.bus
            .nodes_mut()
            .get_mut(at)
            .and_then(|n| n.core_mut())
            .ok_or_else(|| format!("{ENV}: an FX chip without a core"))
    }

    /// Before a tone pass: two PRU iterations, and each FX core gets its half of each frame.
    pub(crate) fn pru_before(&mut self) -> Result<(), String> {
        let Some(mut d) = self.pru.take() else {
            return Ok(());
        };
        let done = self.pru_frame(&mut d);
        self.pru = Some(d);
        done
    }

    fn pru_frame(&mut self, d: &mut PruDelay) -> Result<(), String> {
        let arm = &mut self.arm;
        let mut peek = |a| arm.peek32(a);
        if !d.records(&mut peek) {
            return Ok(());
        }
        if d.pru.is_none() {
            d.start(&mut peek)?;
            // the program's initialisation clears the unit records, and only it writes them
            d.records(&mut peek);
        }
        d.settle()?;
        for (half, buffers) in TAP_BUFFERS.into_iter().enumerate() {
            let Some(frame) = d.iterate(half)? else {
                break;
            };
            for (words, &at) in frame.chunks(HALF_WORDS as usize).zip(&d.fx) {
                let core = self.fx_core(at)?;
                for base in buffers {
                    for (k, &w) in words.iter().enumerate() {
                        core.dm_write(base + k as u32, w)
                            .map_err(|e| format!("{ENV}: tap buffer {base:#x}: {e:?}"))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// After a tone pass: each FX core's line words go into the ring.
    pub(crate) fn pru_after(&mut self) -> Result<(), String> {
        let Some(mut d) = self.pru.take() else {
            return Ok(());
        };
        let mut done = Ok(());
        for (i, at) in d.fx.into_iter().enumerate() {
            if d.pru.is_none() {
                break;
            }
            done = self.fx_core(at).map(|core| {
                let pointer = core.dm_read(LINE_POINTER[i]).unwrap_or(0);
                // zero until the core's first pass sets it
                if LINE_BUFFERS.contains(&pointer) {
                    for (half, start) in [pointer, pointer + SECOND_LINE].into_iter().enumerate() {
                        let lines: [u32; LINE_WORDS as usize] =
                            std::array::from_fn(|k| core.dm_read(start + k as u32).unwrap_or(0));
                        d.keep(i, half, &lines);
                    }
                }
            });
            if done.is_err() {
                break;
            }
        }
        self.pru = Some(d);
        done
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod switch {
    #[test]
    fn the_path_is_on_unless_opted_out() {
        assert!(super::enabled(None) && super::enabled(Some("1")));
        assert!(!super::enabled(Some("0")) && !super::enabled(Some(" Off ")));
    }
}
