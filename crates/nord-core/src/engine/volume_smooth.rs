//! Smoother of the master volume (volume pedal / MIDI Volume), as the firmware has it on the
//! words CC7 writes.
//!
//! VERIFIED: the ARM turns CC7 into the FX core 1 gate words `DM 0xC2893/4` and `0xC28A2/3`
//! (`docs/research/arm-control-laws.md` s3). The gate stage (`0x244C7A`) keeps
//! `s = c * s + (1 - c) * target` per DSP pass, with `c` the word `0x3F7EB851` of each gate unit.
//! On the oracle the state of the CC7 gate after 1, 2, 101 and 1001 passes is `1 - 0.995^n`
//! (`sharc-fxlive --msg 0xC2893=f1.0 --dump 0xC2892:12`, `docs/research/master-stage-clamp.md`
//! s8). Passes: 21,701 a second (`docs/research/fx-mod-call-rate.md`).
//! ASSUMED: a Swell pedal in Volume function writes the same gates (as for its law).
//! Checked by `tests::the_pole_is_the_gate_units_image_word` (the pole; the oracle state runs are
//! not repeated).

use super::Stage4Engine;
use crate::organ::FIRMWARE_FRAME_RATE_HZ;

/// VERIFIED: the coefficient of the CC7 gate units, image word `0x3F7EB851`.
/// Checked by `tests::the_pole_is_the_gate_units_image_word`.
const POLE: f32 = f32::from_bits(0x3F7E_B851);
/// ASSUMED: not a firmware value. -120 dB, far under anything audible. The gain takes the target
/// once it is this close: an `f32` one-pole would stall just short of
/// it (or run into subnormals at zero). The test `it_reaches_the_target_after_a_move` pins it.
const SETTLED: f32 = 1.0e-6;
/// VERIFIED: DSP frames per FX pass on a piano/organ unit (`2 * block_count` with `block_count = 1`,
/// 21,701 passes a second at `F = 43,402.34 Hz`, `docs/research/fx-mod-call-rate.md` s2);
/// checked by `tools/verify_engine_cbin_w20_provenance.py`.
const FRAMES_PER_PASS: f32 = 2.0;

/// One-pole toward the volume gain, stepped once per engine frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct VolumeSmoother {
    gain: Option<f32>,
    coeff: f32,
    on: bool,
}

impl VolumeSmoother {
    pub(super) fn new(sample_rate: f32) -> Self {
        let passes = FIRMWARE_FRAME_RATE_HZ as f32 / FRAMES_PER_PASS;
        Self {
            gain: None,
            // the same time constant at the engine's rate
            coeff: 1.0 - POLE.powf(passes / sample_rate.max(1.0)),
            on: true,
        }
    }

    /// The gain of the next frame. The first frame of an engine takes the target at once.
    #[inline]
    pub(super) fn next(&mut self, target: f32) -> f32 {
        let gain = match self.gain {
            Some(g) if self.on => {
                let next = g + self.coeff * (target - g);
                if next == g || (target - next).abs() < SETTLED {
                    target
                } else {
                    next
                }
            }
            _ => target,
        };
        self.gain = Some(gain);
        gain
    }
}

impl Stage4Engine {
    /// Turns the master volume smoother off (`--legacy-master-volume-step`) or on.
    pub fn set_master_volume_smooth(&mut self, on: bool) {
        self.volume_smoother.on = on;
    }

    /// Whether the master volume is smoothed.
    pub fn master_volume_smooth(&self) -> bool {
        self.volume_smoother.on
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::{cc, MidiEvent};

    /// The oracle's state: `1 - 0.995^n` after `n` passes of a unit step.
    #[test]
    fn a_step_follows_the_firmware_pole_in_seconds() {
        for fs in [44_100.0f32, 48_000.0, 96_000.0] {
            let mut s = VolumeSmoother::new(fs);
            s.next(0.0);
            let frames = (fs * 0.02) as usize;
            let got = (0..frames).map(|_| s.next(1.0)).last().unwrap();
            let passes = (frames as f32 / fs) * (FIRMWARE_FRAME_RATE_HZ as f32 / 2.0);
            let want = 1.0 - 0.995f32.powf(passes);
            assert!((got - want).abs() < 1e-3, "{fs}: {got} vs {want}");
        }
    }

    /// The coefficient words of the two CC7 gate units (`DM 0xC2892` and `0xC28A1`, words 5 and
    /// 6) in FX core 1 of the OS update file (`NS4_WAVE_TABLES`; skips without it).
    #[test]
    fn the_pole_is_the_gate_units_image_word() {
        use crate::dsp_image::{self, ldr};
        let Ok(path) = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV) else {
            nord_testskip::skip(
                "NS4_WAVE_TABLES unset: skipping a test that needs the OS update file",
            );
            return;
        };
        let code = dsp_image::bank0_code(std::path::Path::new(path.trim())).unwrap();
        let sram = ldr::core_sram(dsp_image::image_of(&code, 0).unwrap(), 0).unwrap();
        for a in [0xC_2897, 0xC_2898, 0xC_28A6, 0xC_28A7] {
            assert_eq!(ldr::dm_word(&sram, a), POLE.to_bits(), "DM {a:#x}");
        }
    }

    #[test]
    fn a_constant_volume_and_the_opt_out_are_exact() {
        let mut s = VolumeSmoother::new(48_000.0);
        assert!((0..100).all(|_| s.next(0.3) == 0.3));
        s.on = false;
        assert_eq!(s.next(0.9), 0.9);
    }

    #[test]
    fn it_reaches_the_target_after_a_move() {
        let mut s = VolumeSmoother::new(48_000.0);
        for target in [1.0f32, 0.0, 1.0] {
            let got = (0..48_000).map(|_| s.next(target)).last();
            assert_eq!(got, Some(target));
        }
    }

    #[test]
    fn the_engine_smooths_a_midi_volume_step() {
        let mut e = Stage4Engine::new(48_000.0);
        e.render_frame();
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller: cc::VOLUME,
            value: 0,
        });
        e.render_frame();
        let gain = e.volume_smoother.gain.unwrap();
        assert!(gain > 0.99 && gain < 1.0, "{gain}");
    }
}
