//! Answer the ARM's reads of DSP-computed words from the running cores
//! (`LleEngine::set_live_return`, the layer of `nord_arm::machine::dsp_live`). Off in the library,
//! on by default in `lle_engine_run` ([`ENV`]).
//!
//! After each tick's passes, every word the ARM has read but never written is copied from the core
//! that owns it (`(comm, core)` of the router) into the return source. It replaces the hand listed
//! feeds of `return_feed.rs` for reads nobody listed. ASSUMED (the layer as a stand-in for the
//! synchronous SPI read of the hardware, D1493): one tick late, and a poll inside one tick still
//! sees no change. A word whose chip has no node is left alone.

use crate::arm::ArmHost;
use crate::engine::LleEngine;
use crate::return_feed::install_word_read;
use nord_arm::machine::dsp_live::{LiveWords, Word};

/// The sample chip's voice level ring, `(comm 4, core 0)`: 57 words, one byte per level.
///
/// VERIFIED (OS v1.66, `tools/verify_nord_lle_provenance.py`): the ARM forms the DM address it
/// reads as `0x92772` plus half a voice number, so the ring starts there with two voices per word.
///
/// EMPIRICAL: the length, 57 words for the 114 voices of [`record_gain_words`], and that the SMP
/// ISR writes it (listing read, `docs/research/piano-resonance-voices.md` s1). The ARM reads each word once per walk, so a
/// word fetched only after its first read answers 0, which the String Res job takes for a loud
/// voice; these words are therefore fetched from the start (same note, s7).
const LEVEL_RING: std::ops::Range<u32> = 0x9_2772..0x9_27AB;
const LEVEL_RING_CHIP: u32 = 4;

/// The gain `L` (slew field `F15`) of each of the sample chip's 114 voice records, at
/// `0x92848 + 54 k + 15`.
///
/// VERIFIED: the record layout of `tools/arm_smp_slew_init.py` (`addr`); the release routine of
/// the timed-ramp piano sounds reads it (`0xC00B6318`, OS v1.66), once per voice at the key
/// release (`lle_engine_run --return-log`, `docs/research/lle-ramp-release-read.md`). Checked by
/// `tests::the_voice_gain_words_are_fetched_from_the_start`. A word fetched only after that one
/// read answers 0, the ramp step is then 0 and the released note never ends.
fn record_gain_words() -> impl Iterator<Item = u32> {
    (0..114).map(|record| 0x9_2848 + 54 * record + 15)
}

/// The variable of `lle_engine_run`'s default, the one `tools/lle_full_census.py` already reads.
pub const ENV: &str = "NS4_LLE_LIVE_RETURN";

/// Whether a value of [`ENV`] leaves the layer on for `lle_engine_run`: on unless it is `0`,
/// `false` or `off`.
pub fn enabled(value: Option<&str>) -> bool {
    crate::fx_fir::enabled(value)
}

impl<A: ArmHost> LleEngine<A> {
    /// Turns the layer on; needs a machine with a return source and a known OS.
    pub fn set_live_return(&mut self) -> Result<(), String> {
        let m = self
            .arm
            .machine_dbg()
            .ok_or("live return: this ARM host has no machine")?;
        install_word_read(m)?;
        let r = m
            .dsp_return
            .as_mut()
            .ok_or("live return: no return source")?;
        let mut live = LiveWords::default();
        for dm in LEVEL_RING.chain(record_gain_words()) {
            live.want((LEVEL_RING_CHIP, 0, dm));
        }
        r.live = Some(live);
        self.live_return = true;
        Ok(())
    }

    /// The words the ARM has asked the live cores for, in first-read order.
    pub fn live_words(&mut self) -> Vec<Word> {
        let r = self.arm.machine_dbg().and_then(|m| m.dsp_return.as_ref());
        r.and_then(|r| r.live.as_ref())
            .map_or_else(Vec::new, |l| l.wanted().to_vec())
    }

    /// Fetches the wanted words (after each tick's passes).
    pub(crate) fn forward_live_return(&mut self) {
        if !self.live_return {
            return;
        }
        let Some(m) = self.arm.machine_dbg() else {
            return;
        };
        let Some(live) = m.dsp_return.as_mut().and_then(|r| r.live.as_mut()) else {
            return;
        };
        for i in 0..live.wanted().len() {
            let word @ (chip, core, dm) = live.wanted()[i];
            let value = owner(&self.router, chip, core)
                .and_then(|n| self.bus.nodes_mut()[n].core_mut())
                .and_then(|c| c.dm_peek(dm));
            if let Some(v) = value {
                live.set(word, v);
            }
        }
    }
}

/// The node of `(comm, core)` as the reads name them.
fn owner(router: &crate::route::Router, chip: u32, core: u32) -> Option<usize> {
    router.owner(u8::try_from(chip).ok()?, u8::try_from(core).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm::Arm0;
    use crate::core_alias::tests::two_chips;
    use nord_arm::machine::Machine;

    #[test]
    fn the_default_is_on_and_zero_false_or_off_turn_it_off() {
        assert!(enabled(None));
        assert!(enabled(Some("1")));
        for off in ["0", " false ", "OFF"] {
            assert!(!enabled(Some(off)), "{off}");
        }
    }

    #[test]
    fn a_double_without_a_machine_is_refused_and_the_layer_stays_off() {
        let mut e = two_chips();
        assert!(e.set_live_return().is_err());
        e.forward_live_return();
        assert!(e.live_words().is_empty());
    }

    #[test]
    fn a_step_copies_the_wanted_word_of_its_core_into_the_return_source() {
        let mut arm = Arm0::from_booted(Machine::new(), 0);
        let (mut chips, routes) = crate::core_alias::tests::two_chip_parts();
        chips.truncate(1);
        (chips[0].comm, chips[0].core) = (1, 1);
        chips[0]
            .node
            .core_mut()
            .unwrap()
            .dm_write(0xB_0168, 77)
            .unwrap();
        arm.machine.install_dsp_return();
        let mut e = LleEngine::new(arm, chips, routes, crate::engine::Precision::Exact).unwrap();
        e.set_live_return().unwrap();
        let read = |e: &mut LleEngine<Arm0>| {
            let mut out = [0u32];
            let r = e.arm.machine.dsp_return.as_mut().unwrap();
            r.read(1, 0x282C_05A0, &mut out);
            out[0]
        };
        assert_eq!(read(&mut e), 0, "not fetched yet");
        e.forward_live_return();
        assert_eq!(read(&mut e), 77);
        // the level ring and the voice gains are fetched ahead of anything the ARM reads
        let words = e.live_words();
        assert_eq!(words.len(), 57 + 114 + 1);
        assert_eq!(words[0], (4, 0, 0x9_2772));
        assert_eq!(words[56], (4, 0, 0x9_27AA));
        assert_eq!(words[171], (1, 1, 0xB_0168));
    }

    #[test]
    fn the_voice_gain_words_are_fetched_from_the_start() {
        let words: Vec<u32> = record_gain_words().collect();
        assert_eq!(words.len(), 114);
        // records 0, 1 and 2, as the release of a three voice note reads them
        assert_eq!(words[..3], [0x9_2857, 0x9_288D, 0x9_28C3]);
    }
}
