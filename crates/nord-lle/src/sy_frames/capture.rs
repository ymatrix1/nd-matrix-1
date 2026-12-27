//! Reads one sample voice of the SY chip after each of its audio interrupts.

use nord_sharc::core::Core;

/// Voice records of the SY image. VERIFIED: `python tools/check_sy_return.py`.
const REC_BASE: u32 = 0x9_2400;
const REC_STRIDE: u32 = 0x38;
const VOICES: u32 = 56;
/// Record words. VERIFIED on the SY oracle for position, step, gains and kernel
/// (`docs/research/sy-smp-audio.md` s4, `sy-dsp-map.md` s1); checked by `tools/check_sy_return.py`
/// for the state word.
const GAIN: u32 = 0x08;
const STATE: u32 = 0x14;
const POSITION: u32 = 0x2B;
const STEP: u32 = 0x2D;
const BUS: u32 = 0x33;
const KERNEL: u32 = 0x3B;
/// Stage A state of a playing voice. VERIFIED: `tools/check_sy_return.py`.
const PLAYING: u32 = 0x1C_0851;
/// Position word the prepare state writes: frame -2.5. VERIFIED: read back on the oracle
/// (`oracle_sy_voice.rs`, `engine_render_with_firmware_words_matches_the_oracle_frames`).
pub(super) const START_POSITION: u32 = 0xFB00_0000;
/// Frame buffer pointer and its first half.
///
/// VERIFIED: the values of `live_sy.rs`, checked by
/// `the_sy_start_up_stores_the_default_frame_buffer_pointer`.
const FRAME_POINTER: u32 = 0x9_3590;
const FRAME_DEFAULT: u32 = 0x9_32CA;
/// The second frame of an interrupt sits one 40 word slice on, packed (`sy_slots.rs`).
const PACKED_SLICE: u32 = 40;

/// What one audio interrupt did for the voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interrupt {
    /// Position word the interrupt started from (7 bit ring frame, 8 bit phase, 17 more bits).
    pub position: u32,
    /// Step word of the interrupt; the position moves by twice it.
    pub step: u32,
    /// Left and right voice gain.
    pub gain: [f32; 2],
    /// Sinc kernel index, from the kernel base word.
    pub kernel: usize,
    /// Left, right of the first frame and left, right of the second (unpacked, low bit lost).
    pub words: [f32; 4],
}

/// Follows the first voice that starts playing.
#[derive(Clone, Debug, Default)]
pub struct VoiceTap {
    voice: Option<u32>,
    position: u32,
    /// One entry per interrupt since the voice started.
    pub interrupts: Vec<Interrupt>,
}

impl VoiceTap {
    /// Looks at the chip. Call it after every engine tick: the SY runs at most one interrupt per
    /// tick (21,701 Hz against 24,000 Hz).
    pub fn sample(&mut self, core: &Core) {
        let read = |a: u32| core.dm_peek(a).unwrap_or(0);
        let Some(voice) = self
            .voice
            .or_else(|| (0..VOICES).find(|v| read(REC_BASE + REC_STRIDE * v + STATE) == PLAYING))
        else {
            return;
        };
        let rec = |k: u32| read(REC_BASE + REC_STRIDE * voice + k);
        let position = rec(POSITION);
        if self.voice.is_none() {
            self.voice = Some(voice);
            self.position = START_POSITION;
        }
        if position == self.position || rec(STATE) != PLAYING {
            return;
        }
        let pointer = read(FRAME_POINTER);
        let frame = if (0x9_0000..0x10_0000).contains(&pointer) {
            pointer
        } else {
            FRAME_DEFAULT
        } + rec(BUS);
        let word = |o: u32| f32::from_bits(read(frame + o));
        let packed = |o: u32| f32::from_bits(read(frame + PACKED_SLICE + o) << 1);
        self.interrupts.push(Interrupt {
            position: self.position,
            step: rec(STEP),
            gain: [f32::from_bits(rec(GAIN)), f32::from_bits(rec(GAIN + 1))],
            kernel: (rec(KERNEL).wrapping_sub(0xE_3400) / 0xC00) as usize,
            words: [word(0), word(1), packed(0), packed(1)],
        });
        self.position = position;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sy_frames::support::{poke_voice, synthetic_core};

    #[test]
    fn a_playing_voice_is_recorded_once_per_position_change() {
        let mut core = synthetic_core();
        let mut tap = VoiceTap::default();
        tap.sample(&core);
        assert!(tap.interrupts.is_empty(), "no voice plays");
        poke_voice(&mut core, 3, 0xFB00_0000 + 2 * 0x100);
        tap.sample(&core);
        tap.sample(&core);
        assert_eq!(tap.interrupts.len(), 1);
        let i = tap.interrupts[0];
        assert_eq!((i.position, i.step, i.kernel), (START_POSITION, 0x100, 2));
        assert_eq!(i.gain, [2.0, 4.0]);
        assert_eq!(i.words, [0.5, -0.5, 0.25, -0.25]);
        poke_voice(&mut core, 3, 0xFB00_0000 + 4 * 0x100);
        tap.sample(&core);
        assert_eq!(tap.interrupts[1].position, START_POSITION + 2 * 0x100);
    }
}
