//! Opt-in tap of the synth voice buses of the tone cores (`VoiceTap`).
//!
//! A synth voice (oscillator stage A, filter stage B) ends in a channel record
//! `DM(0xC1F89 + 0x36 c)`. The Filter Drive stage then multiplies it by the amp gain (envelope
//! times velocity) and adds it into the bus of its strip, `DM(0xB135C + 8 s)`
//! (`docs/research/synth-voice-output-stage.md`). The assumed routes install nothing that moves
//! that bus to the FX cores, so a synth program is digital silence there
//! (`docs/research/lle-synth-voice-path.md`). This tap is the stand-in for the missing path: after
//! every pass it adds the strip buses to the node's output frames (default off).
//!
//! * `VERIFIED`: record base `0xC1F96` and record stride `0x36` = the `I2` loads of the stage
//!   calls in `ORG/core1_sram.bin` (v1.66, bytes `0x24F53E` and `0x24F560`), checked by
//!   `the_tone_images_hold_the_output_pointer_and_voice_record_words` (`NS4_LLE_DIR`).
//! * `VERIFIED`: bus 0 holds `level * post * T(drive * gain * pre * x)` of voice 0 on PNO core 2
//!   (`tools/synth_voice_stage.py`, one voice, max error 7.1e-9).
//! * `EMPIRICAL`: the bus is a sum over voices (peak 0.37 with one note, 0.79 with three, one
//!   run each) and it releases with the key (`synth-voice-output-stage.md` s3).
//! * `EMPIRICAL`: 6 strip buses of 8 words (the 48 words cleared at pass start,
//!   `gate-float-consumer.md`; only strip 0 was seen nonzero).
//! * `ASSUMED`: 2:1 decimation by averaging sample pairs (stage rate = twice the 43,402.34 Hz bus
//!   frame rate, no anti-alias filter), and unity gain from the bus to the output: the layer
//!   level, pan and effects of the FX cores are not in this path.

mod dump;

use super::audio_bus::Frame;
use crate::core::Core;

/// First stage output word of channel 0: the record base minus 13. VERIFIED (v1.66,
/// `tools/verify_nord_sharc_pt2.py`: `audio_bus_voice_table`): the voice table at DM word `0xC0B6A`
/// (16 slots of `0x26` words) of ORG core 1, ORG core 2 and PNO core 2 holds, in slot `c`, the
/// record base `VOICE_BASE + 13 + c * VOICE_STRIDE` in word 0 and `VOICE_BASE + c * VOICE_STRIDE`
/// in words 4 and 5.
pub const VOICE_BASE: u32 = 0xC_1F89;
/// Words between channel records (`0x36`). VERIFIED
/// (`the_tone_images_hold_the_output_pointer_and_voice_record_words`), see the module note.
pub const VOICE_STRIDE: u32 = 0x36;
/// Channels of the stage (4 slots, x and y of the SIMD pair). EMPIRICAL (`org-stage-map` s2
/// listing reading, no test).
pub const VOICE_CHANNELS: usize = 8;
/// Words read per channel: 4 samples, each an L/R pair.
/// EMPIRICAL: `docs/research/synth-e2e-oracle-vs-native.md` s4 (4 samples per pass at the stage
/// rate, each an L/R pair); checked by a dump of the moved records of `noarpA` (12,000 ticks),
/// where the 8-word windows changed as one unit (`lle-synth-voice-path.md`). The stage code was
/// not re-disassembled for this constant.
const WORDS: usize = 8;

/// First word of the strip 0 bus (`DM(0xB135C + 8 s)`). VERIFIED for strip 0
/// (`tools/synth_voice_stage.py`; words 2 and 3 of every slot of the same voice table,
/// `tools/verify_nord_sharc_pt2.py`: `audio_bus_voice_table`). EMPIRICAL (listing,
/// `org-stage-map.md` s3): the pointer table steps it by 8 per strip.
pub const BUS_BASE: u32 = 0xB_135C;
/// Strip buses read. EMPIRICAL, see the module note.
pub const BUS_STRIPS: u32 = 6;

/// The tap, its optional record dump and the dump's memory of the previous pass.
#[derive(Clone, Debug)]
pub struct VoiceTap {
    prev: [[u32; WORDS]; VOICE_CHANNELS],
    dump: Option<dump::Dump>,
}

impl Default for VoiceTap {
    fn default() -> Self {
        Self {
            prev: [[0; WORDS]; VOICE_CHANNELS],
            dump: dump::Dump::from_env(),
        }
    }
}

impl VoiceTap {
    /// The two frames the strip buses add this pass.
    pub fn read(&mut self, core: &mut Core) -> [Frame; 2] {
        self.dump_records(core);
        let mut out = [[0.0f32; 2]; 2];
        for strip in 0..BUS_STRIPS {
            let base = BUS_BASE + WORDS as u32 * strip;
            let mut w = [0.0f32; WORDS];
            for (k, x) in w.iter_mut().enumerate() {
                let v = f32::from_bits(core.dm_read(base + k as u32).unwrap_or(0));
                *x = if v.is_finite() { v } else { 0.0 };
            }
            for (n, frame) in out.iter_mut().enumerate() {
                let (a, b) = (4 * n, 4 * n + 2);
                frame[0] += 0.5 * (w[a] + w[b]);
                frame[1] += 0.5 * (w[a + 1] + w[b + 1]);
            }
        }
        out
    }

    /// `NS4_VOICE_DUMP`: the records that moved since the last pass (a freed voice keeps its last
    /// words). The dump is what a stage comparison reads; it is not part of the output.
    fn dump_records(&mut self, core: &mut Core) {
        let Some(d) = &self.dump else {
            return;
        };
        for (c, prev) in self.prev.iter_mut().enumerate() {
            let base = VOICE_BASE + VOICE_STRIDE * c as u32;
            let mut w = [0u32; WORDS];
            for (k, x) in w.iter_mut().enumerate() {
                *x = core.dm_read(base + k as u32).unwrap_or(0);
            }
            let moved = w != *prev && w.iter().any(|&x| x != 0);
            *prev = w;
            if moved {
                d.record(c, &w);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::support::core_with;

    fn put(c: &mut Core, base: u32, words: [f32; WORDS]) {
        for (k, w) in words.iter().enumerate() {
            c.dm_write(base + k as u32, w.to_bits()).unwrap();
        }
    }

    #[test]
    fn a_bus_adds_the_average_of_each_sample_pair() {
        let mut c = core_with(&[0x0000]);
        let mut t = VoiceTap::default();
        put(&mut c, BUS_BASE, [1.0, 1.0, 3.0, 3.0, -2.0, -2.0, 0.0, 0.0]);
        assert_eq!(t.read(&mut c), [[2.0, 2.0], [-1.0, -1.0]]);
    }

    #[test]
    fn the_voice_record_ahead_of_the_amp_is_not_heard() {
        let mut c = core_with(&[0x0000]);
        let mut t = VoiceTap::default();
        put(&mut c, VOICE_BASE, [1.0; WORDS]);
        assert_eq!(t.read(&mut c), [[0.0; 2]; 2]);
    }

    #[test]
    fn strips_add_a_steady_bus_stays_and_a_non_finite_word_is_silence() {
        let mut c = core_with(&[0x0000]);
        let mut t = VoiceTap::default();
        put(&mut c, BUS_BASE, [1.0; WORDS]);
        let mut bad = [4.0; WORDS];
        bad[0] = f32::NAN;
        put(&mut c, BUS_BASE + 8 * (BUS_STRIPS - 1), bad);
        // last strip: first pair (NaN -> 0, 4) averages 2.0 in L
        assert_eq!(t.read(&mut c)[0], [3.0, 5.0]);
        assert_eq!(t.read(&mut c)[0], [3.0, 5.0], "equal passes are audio");
        put(&mut c, BUS_BASE, [0.0; WORDS]);
        put(&mut c, BUS_BASE + 8 * (BUS_STRIPS - 1), [0.0; WORDS]);
        assert_eq!(t.read(&mut c), [[0.0; 2]; 2]);
    }

    #[test]
    fn the_geometry_matches_the_documented_addresses() {
        assert_eq!(VOICE_BASE + VOICE_STRIDE, 0xC1FBF);
        assert_eq!(VOICE_BASE + 7 * VOICE_STRIDE, 0xC2103);
        assert_eq!(BUS_BASE + 8 * BUS_STRIPS, 0xB138C);
    }
}
