//! [`LleEngine::process_block`]: the engine's output as blocks at the host rate.
//!
//! The call steps the ARM and the DSP passes until the block is full, converts the DSP floats as
//! the FX chip's DAC word does ([`dac_sample`]) and resamples them ([`Resampler`]). After
//! [`LleEngine::prepare_block`] and a warm-up it makes no allocator call on the paths the test
//! `tests/engine_no_alloc.rs` covers, takes no lock and does no file or network I/O. It is not
//! fast enough for an audio callback (`docs/research/lle-live-backend.md`): call it from a worker
//! thread.

use crate::arm::ArmHost;
use crate::engine::LleEngine;
use crate::resample::Resampler;

/// Largest DAC float.
///
/// VERIFIED: `R = FIX CLIP(2 x, 0.999) BY 31` at `0x121321..0x121343` of FX Core1
/// (`docs/research/piano-receiver-scale.md` s1, run of the v1.66 image); the clip immediate at
/// `0x121321` is read back by `the_dac_clip_is_the_immediate_of_the_fx_image` (`NS4_LLE_DIR`).
pub const DAC_CLIP: f32 = 0.999;

/// The DAC word of one host-buffer float, as a fraction of full scale (`word / 2^31`).
/// NaN and infinity become silence.
pub fn dac_sample(x: f32) -> f32 {
    if x.is_finite() {
        (2.0 * x).clamp(-DAC_CLIP, DAC_CLIP)
    } else {
        0.0
    }
}

/// Host frames kept free in the engine buffer: one step adds at most one pass of 2 frames.
const HOST_ROOM: usize = 64;

/// What one block did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// Frames the engine produced; the rest of the block is silence.
    pub frames: usize,
    /// ARM ticks run.
    pub ticks: u64,
}

impl<A: ArmHost> LleEngine<A> {
    /// Takes the memory [`Self::process_block`] needs. Call once, before the first block. From
    /// here on the ARM prints no warning text (it would allocate and write to stderr inside a
    /// block); read [`Self::arm_warning_counts`] instead.
    pub fn prepare_block(&mut self) {
        self.reserve_host(HOST_ROOM);
        if let Some(m) = self.arm.machine_dbg() {
            m.quiet_warnings = true;
        }
    }

    /// `(irq_time_resumed, irq_while_masked)` of the ARM since its power-on, the counters its
    /// warnings report (`arm_faults`); `None` for a host without a machine.
    pub fn arm_warning_counts(&mut self) -> Option<(u64, u64)> {
        let m = self.arm.machine_dbg()?;
        Some((m.irq_time_resumed, m.irq_while_masked))
    }

    /// Fills `left` and `right` (the shorter length counts) with the next frames at the rate of
    /// `rs`. It consumes the host buffer, so [`Self::host`] and [`Self::digest`] then cover only
    /// frames not yet read. A faulted engine, or one that produces nothing (no route to the
    /// host), gives silence for the rest; [`Self::fault`] says why.
    pub fn process_block(
        &mut self,
        rs: &mut Resampler,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Block {
        let want = left.len().min(right.len());
        // the same generous cap as `render`
        let cap = want as u64 * 8 + 4096;
        let mut out = Block::default();
        let mut read = 0;
        while out.frames < want {
            if let Some((l, r)) = rs.pop() {
                left[out.frames] = l;
                right[out.frames] = r;
                out.frames += 1;
            } else if read < self.bus.host.left.len() {
                rs.push(
                    dac_sample(self.bus.host.left[read]),
                    dac_sample(self.bus.host.right[read]),
                );
                read += 1;
            } else {
                self.discard_host(read);
                read = 0;
                // `fault` is checked first: `step` on a faulted engine clones the message
                if out.ticks >= cap || self.fault().is_some() || self.step().is_err() {
                    break;
                }
                out.ticks += 1;
            }
        }
        self.discard_host(read);
        left[out.frames..].fill(0.0);
        right[out.frames..].fill(0.0);
        out
    }

    fn discard_host(&mut self, n: usize) {
        self.bus.host.left.drain(..n);
        self.bus.host.right.drain(..n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arm::FakeArm;
    use crate::engine::Precision;

    #[test]
    fn the_dac_clip_is_the_immediate_of_the_fx_image() {
        let Some(dir) = std::env::var_os("NS4_LLE_DIR") else {
            nord_testskip::skip("NS4_LLE_DIR not set (firmware images)");
            return;
        };
        let path = std::path::Path::new(&dir).join("FX/core1_sram.bin");
        let image = std::fs::read(path).expect("FX Core1 image");
        // 48-bit immediate load: opcode parcel, then the high and the low half of the value
        let at = 2 * 0x12_1321;
        let half = |i: usize| u32::from(u16::from_le_bytes([image[i], image[i + 1]]));
        assert_eq!(half(at + 2) << 16 | half(at + 4), DAC_CLIP.to_bits());
    }

    #[test]
    fn the_dac_word_is_twice_the_float_clipped_at_0_999() {
        let word = |x: f32| (dac_sample(x) * 2_147_483_648.0) as i32 as u32;
        assert_eq!(word(0.25), 0x4000_0000);
        assert_eq!(word(-0.2), 0xCCCC_CCC0);
        assert_eq!(word(0.7), 0x7FDF_3B80);
        assert_eq!(dac_sample(-3.0), -DAC_CLIP);
        assert_eq!(
            (dac_sample(f32::NAN), dac_sample(f32::INFINITY)),
            (0.0, 0.0)
        );
    }

    #[test]
    fn a_double_has_no_warning_counts() {
        let mut e = LleEngine::new(FakeArm::default(), vec![], vec![], Precision::Exact).unwrap();
        e.prepare_block();
        assert_eq!(e.arm_warning_counts(), None);
    }

    #[test]
    fn a_block_carries_the_dac_values_of_the_host_frames() {
        let mut e = LleEngine::new(FakeArm::default(), vec![], vec![], Precision::Exact).unwrap();
        e.bus.host.left.resize(512, -0.2);
        e.bus.host.right.resize(512, 0.7);
        e.prepare_block();
        let mut rs = Resampler::new(48_000).unwrap();
        let (mut l, mut r) = ([0.0f32; 256], [0.0f32; 256]);
        let b = e.process_block(&mut rs, &mut l, &mut r);
        assert_eq!((b.frames, b.ticks), (256, 0));
        // past the filter's 96 input frames: constants of the DAC word (doubled, clipped)
        for (l, r) in l.iter().zip(&r).skip(200) {
            assert!((l + 0.4).abs() < 1e-4, "{l}");
            assert!((r - DAC_CLIP).abs() < 1e-4, "{r}");
        }
    }

    #[test]
    fn an_engine_without_output_gives_a_silent_block_and_bounded_work() {
        let mut e = LleEngine::new(FakeArm::default(), vec![], vec![], Precision::Exact).unwrap();
        e.prepare_block();
        let mut rs = Resampler::new(48_000).unwrap();
        let (mut l, mut r) = ([1.0f32; 64], [1.0f32; 64]);
        let b = e.process_block(&mut rs, &mut l, &mut r);
        // the resampler's history is zero, so it may hand out nothing but silence
        assert_eq!((b.frames, b.ticks), (0, 64 * 8 + 4096));
        assert!(l.iter().chain(&r).all(|v| *v == 0.0));
    }

    #[test]
    fn a_faulted_engine_stops_at_once() {
        let arm = FakeArm {
            fail_at: Some(0),
            ..Default::default()
        };
        let mut e = LleEngine::new(arm, vec![], vec![], Precision::Exact).unwrap();
        let mut rs = Resampler::new(48_000).unwrap();
        let (mut l, mut r) = ([0.0f32; 8], [0.0f32; 8]);
        assert_eq!(e.process_block(&mut rs, &mut l, &mut r), Block::default());
        assert!(e.fault().is_some());
        assert_eq!(e.process_block(&mut rs, &mut l, &mut r), Block::default());
    }
}
