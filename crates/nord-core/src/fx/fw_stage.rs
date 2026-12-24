//! Frame-by-frame adapter around [`super::FwCompressor`] for the master bus (opt-in).
//!
//! The firmware routine works on blocks of 4 stereo frames, so the stage collects 4 frames,
//! processes the block and releases it one block later: **latency 4 frames (83 us at 48 kHz)**,
//! the first 4 output frames are silence. Allocation free and `Copy`.
//!
//! The chip calls a unit's compressor once per DSP pass, and a pass is 2 frames on the piano and
//! organ units (row offsets `M3 = 0`, `M4 = 2`) and 4 frames at twice the rate on the synth units
//! (`4`, `6`): 21,701 envelope steps a second on both
//! (`docs/research/fx-compressor-validate.md` s5). One call per 4 engine frames is half of that.
//! [`FwCompressorStage::set_call_frames`] with 2 gives the firmware's call rate at the frame rate
//! `F`: the two frames are presented twice, which is what the piano row's offsets read, and the
//! latency becomes 2 frames. For a synth unit this holds each frame for two of its `2 F` samples
//! (ASSUMED; the block peak is the same).

use super::fw_compressor::FwCompressor;

/// Master-bus stage: 4-frame input buffer, 4-frame output buffer and the compressor.
#[derive(Debug, Clone, Copy)]
pub(super) struct FwCompressorStage {
    comp: FwCompressor,
    input: [[f32; 2]; 4],
    output: [[f32; 2]; 4],
    pos: usize,
    /// Engine frames per call: 4, or 2 for the firmware's call rate.
    frames: usize,
}

impl FwCompressorStage {
    pub(super) fn new(comp: FwCompressor) -> Self {
        Self {
            comp,
            input: [[0.0; 2]; 4],
            output: [[0.0; 2]; 4],
            pos: 0,
            frames: 4,
        }
    }

    /// The compressor context (live parameter fills).
    pub(super) fn compressor_mut(&mut self) -> &mut FwCompressor {
        &mut self.comp
    }

    /// Engine frames per call, 2 or 4 (anything else is 4). A change drops the buffered block.
    pub(super) fn set_call_frames(&mut self, frames: usize) {
        let frames = if frames == 2 { 2 } else { 4 };
        if frames != self.frames {
            self.frames = frames;
            self.input = [[0.0; 2]; 4];
            self.output = [[0.0; 2]; 4];
            self.pos = 0;
        }
    }

    /// Pushes one frame and returns the frame of the previous block at the same position.
    #[inline]
    pub(super) fn process_frame(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let out = self.output[self.pos];
        self.input[self.pos] = frame;
        self.pos += 1;
        if self.pos == self.frames {
            self.pos = 0;
            let n = self.frames;
            let mut block: [f32; 8] = std::array::from_fn(|i| self.input[(i / 2) % n][i % 2]);
            self.comp.process_block(&mut block);
            self.output = std::array::from_fn(|k| [block[2 * k], block[2 * k + 1]]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level word after `n` engine frames of silence following a loud burst.
    fn output_after_release(call_frames: usize, n: usize) -> f32 {
        let comp = crate::fx::fw_params::compressor_for_amount_row(127.0);
        let mut st = FwCompressorStage::new(comp);
        st.set_call_frames(call_frames);
        for _ in 0..4_000 {
            st.process_frame([0.9, 0.9]);
        }
        let mut out = 0.0;
        for k in 0..n {
            let x = if k + 8 > n { 0.01 } else { 0.0 };
            out = st.process_frame([x, x])[0];
        }
        out
    }

    #[test]
    fn two_frame_calls_release_twice_as_fast() {
        let slow = output_after_release(4, 4_000);
        assert!((output_after_release(2, 2_000) / slow - 1.0).abs() < 0.02);
        assert!(output_after_release(2, 4_000) > 1.02 * slow);
    }

    #[test]
    fn two_frame_calls_match_the_piano_row_offsets_and_delay_two_frames() {
        let comp = crate::fx::fw_params::compressor_for_amount_row(127.0);
        let mut row = comp;
        let mut st = FwCompressorStage::new(comp);
        st.set_call_frames(2);
        let x: Vec<[f32; 2]> = (0..40)
            .map(|n| [0.8 * (n as f32 * 0.7).sin(), 0.3 * (n as f32 * 0.2).cos()])
            .collect();
        let y: Vec<[f32; 2]> = x.iter().map(|&f| st.process_frame(f)).collect();
        assert_eq!(&y[..2], &[[0.0; 2]; 2]);
        // the piano row reads frames 0 and 1 twice (`M3 = 0`, `M4 = 2`)
        row.set_word(crate::fx::fw_compressor::ctx::M3, 0);
        row.set_word(crate::fx::fw_compressor::ctx::M4, 2);
        for (k, pair) in x.chunks(2).take(19).enumerate() {
            let mut block = [
                pair[0][0], pair[0][1], pair[1][0], pair[1][1], 7.0, 7.0, 7.0, 7.0,
            ];
            row.process_block(&mut block);
            assert_eq!(y[2 * k + 2], [block[0], block[1]]);
            assert_eq!(y[2 * k + 3], [block[2], block[3]]);
            assert_eq!(block[4..], [7.0; 4]);
        }
    }

    #[test]
    fn output_is_the_input_delayed_by_one_block_at_unity_gain() {
        let mut st = FwCompressorStage::new(FwCompressor::new());
        let ins: Vec<[f32; 2]> = (0..12)
            .map(|n| [0.01 * n as f32, -0.02 * n as f32])
            .collect();
        let outs: Vec<[f32; 2]> = ins.iter().map(|&f| st.process_frame(f)).collect();
        assert!(outs[..4].iter().all(|f| *f == [0.0, 0.0]));
        for (n, (out, inp)) in outs[4..].iter().zip(&ins).enumerate() {
            for (o, i) in out.iter().zip(inp) {
                assert!((o - i).abs() < 1e-6, "frame {}", n + 4);
            }
        }
    }
}
