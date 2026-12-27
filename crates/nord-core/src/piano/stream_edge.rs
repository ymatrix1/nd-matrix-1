//! Samples the SMP voice reads at the two edges of a `.npno` stroke, where the engine's own
//! "repeat the edge sample" rule differs (`docs/research/piano-stream-edges.md`).
//!
//! Positions are engine positions (index into the decoded stroke). The hardware voice decodes
//! `y_c` and interpolates `y_(c-6) .. y_(c-1)` (VERIFIED, `smp_voice.rs`), so it reads the same
//! six samples `n-2 ..= n+3` as the engine does at position `n = c - 4`. Two places differ:
//!
//! * **Lead.** A voice starts with counter, phase and history offset cleared, so its first call
//!   reads position `-4` ([`LEAD`], [`start_position`]). The engine started at `0`.
//! * **Start.** `y_-4 .. y_-1` are the four history samples of the stroke record (`+0x14`,
//!   `+0x1C`). The voice keeps one 8-word history ring for both the predictor and the kernel, so
//!   the samples that make the first page decode are also the taps in front of the stroke
//!   (VERIFIED against the voice model, test below; the ARM writes them per voice,
//!   `smp-voice-pitch.md`, D205). The two older taps of the first positions are zero, because
//!   the start request clears the ring.
//! * **Loop seam.** The counter wraps by the loop length once it reaches the loop end
//!   (`F-8`, `F-7`, VERIFIED, `smp-slew.md` s3), and the ring keeps the samples decoded before
//!   the wrap. So the sample after `loop_end - 1` is the one decoded at `loop_start`. That
//!   re-decode gives the file's samples because the four samples before the loop end equal the
//!   four before the loop start (VERIFIED on the factory bank, `piano_stream_census`: 23,675 of
//!   23,675 looped channels). For the same reason the older taps right after a wrap need no rule
//!   of their own.
//!
//! Not modelled: the end of a stroke without loop (the voice is freed at `counter >= F-9`, four
//! positions before the engine's end, under the engine's own tail fade).
//! Checked by `tests::taps_match_the_bit_exact_voice_model_from_the_first_position` (voice model;
//! the factory census is not re-run).

use super::q31_kernel::{SmpKernel, TAPS, Y_PER_UNIT};
use super::{LoadedPianoStroke, SampleInterp};

/// VERIFIED (`record_history_equals_the_arm_history_ring`): history samples of a stroke record,
/// `h[-4..-1]` at bytes `+0x14` (left) and `+0x1C`
/// (right); decoding from them matches the 64-frame page overlap bit for bit
/// (`docs/research/nsmp4-and-npno-cnsp-codec.md`, 190 strokes).
/// No committed check repeats that comparison.
pub const HISTORY: usize = 4;

/// EMPIRICAL (emulated SMP image with the ARM's note-on writes, `piano-stream-edges.md` s4):
/// positions the hardware plays before position 0. The ARM writes no counter word; the SMP clears
/// counter, phase accumulator and history offset when it takes the start request, and the first
/// call reads position `-4`.
/// No committed check repeats that comparison.
pub const LEAD: usize = 4;

/// Where a voice starts in `stroke`. With `edges` (`--piano-stream-edges`) a stroke with a record
/// history starts [`LEAD`] positions early under the SMP interpolators.
pub fn start_position(
    stroke: Option<&LoadedPianoStroke>,
    edges: bool,
    interp: SampleInterp,
    start_frame: f64,
) -> f64 {
    let lead = edges
        && interp != SampleInterp::Cubic
        && stroke.is_some_and(|st| st.hw_history.is_some() && !st.pcm.is_empty());
    if lead {
        start_frame - LEAD as f64
    } else {
        start_frame
    }
}

/// Read-only view of one channel of a stroke as the hardware voice sees it.
#[derive(Debug, Clone, Copy)]
pub struct HwStream<'a> {
    pub pcm: &'a [f32],
    /// `h[-4..-1]` in the units of `pcm` (`y / 8192`).
    pub history: [f32; HISTORY],
    /// `(loop_start, loop_end)`, end exclusive.
    pub loop_points: Option<(usize, usize)>,
}

impl HwStream<'_> {
    /// Sample at stream index `i`. `pcm` must not be empty.
    #[inline]
    pub fn sample(&self, i: isize) -> f32 {
        if let Some((ls, le)) = self.loop_points {
            if ls < le && le <= self.pcm.len() && i >= le as isize {
                return self.pcm[ls + (i as usize - le) % (le - ls)];
            }
        }
        match usize::try_from(i) {
            Ok(i) => self.pcm[i.min(self.pcm.len() - 1)],
            Err(_) => usize::try_from(i + HISTORY as isize)
                .map_or(0.0, |h| self.history[h.min(HISTORY - 1)]),
        }
    }

    /// The six kernel taps at integer position `n`, oldest first (`n-2 ..= n+3`).
    #[inline]
    pub fn taps(&self, n: isize) -> [f32; TAPS] {
        std::array::from_fn(|t| self.sample(n + t as isize - 2))
    }

    /// True when the taps at `n` can differ from the engine's edge-repeat rule.
    #[inline]
    pub fn near_edge(&self, n: isize) -> bool {
        n < 2 || self.loop_points.is_some_and(|(_, le)| n + 3 >= le as isize)
    }

    /// [`SmpKernel::interpolate`] (or, with `integer`, [`SmpKernel::interpolate_hw`]) with the
    /// hardware's taps at the edges. Away from the edges it is that call, bit for bit. Positions
    /// from `-LEAD` are the lead of a starting voice.
    #[inline]
    pub fn interpolate(&self, kernel: &SmpKernel, pos: f64, integer: bool) -> Option<f32> {
        if pos < -(LEAD as f64) || pos >= self.pcm.len() as f64 {
            return None;
        }
        // `floor` without the library call: the cast truncates, then step down below zero
        let t = pos as isize;
        let n = t - isize::from((t as f64) > pos);
        if !self.near_edge(n) {
            return if integer {
                kernel.interpolate_hw(self.pcm, pos)
            } else {
                kernel.interpolate(self.pcm, pos)
            };
        }
        let (taps, phase) = (self.taps(n), SmpKernel::phase_of(pos - n as f64));
        Some(if integer {
            let y = taps.map(|v| crate::exact_round::round(v * Y_PER_UNIT) as i32);
            kernel.mac_q31(&y, phase) as f32 / Y_PER_UNIT
        } else {
            kernel.mac_f32(&taps, phase)
        })
    }
}

#[cfg(test)]
mod tests {
    /// Check values of the two ARM history rings of `record_history_equals_the_arm_history_ring`.
    const VOICE_0_HISTORY: u64 = 0x222d_dc8a_d6a3_4a2b;
    const VOICE_1_HISTORY: u64 = 0xac7f_9d32_5587_29d6;

    use super::*;

    fn pcm() -> Vec<f32> {
        (0..16).map(|i| i as f32).collect()
    }

    fn stream(pcm: &[f32], loop_points: Option<(usize, usize)>) -> HwStream<'_> {
        HwStream {
            pcm,
            history: [-4.0, -3.0, -2.0, -1.0],
            loop_points,
        }
    }

    fn plain(p: &[f32], n: usize) -> [f32; TAPS] {
        std::array::from_fn(|t| p[(n + t).saturating_sub(2).min(p.len() - 1)])
    }

    #[test]
    fn start_reads_the_record_history_and_then_silence() {
        let p = pcm();
        let s = stream(&p, None);
        assert_eq!(s.taps(0), [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0]);
        assert_eq!(s.taps(1), [-1.0, 0.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!((s.sample(-4), s.sample(-5), s.sample(-6)), (-4.0, 0.0, 0.0));
    }

    #[test]
    fn a_voice_leads_by_four_positions_only_with_the_edges_and_a_record() {
        let mut snd = crate::piano::NpnoSound::new_synthetic("t", 60, &pcm(), 48_000.0);
        snd.strokes[0].hw_history = Some([[0.0; HISTORY]; 2]);
        let st = Some(&snd.strokes[0]);
        let q = SampleInterp::SmpQ31Hw;
        assert_eq!(start_position(st, true, q, 0.0), -4.0);
        assert_eq!(start_position(st, false, q, 0.0), 0.0);
        assert_eq!(start_position(st, true, SampleInterp::Cubic, 0.0), 0.0);
        assert_eq!(start_position(None, true, q, 0.0), 0.0);
        snd.strokes[0].hw_history = None;
        assert_eq!(start_position(Some(&snd.strokes[0]), true, q, 7.0), 7.0);
    }

    #[test]
    fn loop_end_continues_at_the_loop_start() {
        let p = pcm();
        let s = stream(&p, Some((4, 10)));
        assert_eq!(s.taps(7), [5.0, 6.0, 7.0, 8.0, 9.0, 4.0]);
        assert_eq!(s.taps(9), [7.0, 8.0, 9.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn near_edge_marks_every_position_that_can_differ() {
        let p = pcm();
        for lp in [None, Some((4, 10)), Some((4, 16))] {
            let s = stream(&p, lp);
            let le = lp.map_or(p.len(), |(_, le)| le);
            for n in 0..le {
                let taps = s.taps(n as isize);
                if taps != plain(&p, n) && (lp.is_some() || n < 2) {
                    assert!(s.near_edge(n as isize), "n {n} {lp:?}");
                }
            }
        }
        assert!(!stream(&p, Some((4, 10))).near_edge(5));
    }

    #[test]
    fn a_broken_loop_is_ignored() {
        let p = pcm();
        for lp in [Some((10, 10)), Some((4, 99))] {
            assert_eq!(stream(&p, lp).sample(20), 15.0, "{lp:?}");
        }
    }

    #[test]
    fn interpolate_is_the_plain_kernel_away_from_the_edges() {
        let p: Vec<f32> = (0..32)
            .map(|i| (i as f32 * 0.7).sin() * 1000.0)
            .map(|y| y.round() / Y_PER_UNIT)
            .collect();
        let s = stream(&p, Some((8, 24)));
        let k = SmpKernel::shared();
        for pos in [2.0, 7.25, 20.999] {
            assert_eq!(
                s.interpolate(k, pos, false),
                k.interpolate(&p, pos),
                "{pos}"
            );
            assert_eq!(
                s.interpolate(k, pos, true),
                k.interpolate_hw(&p, pos),
                "{pos}"
            );
        }
        assert_eq!(s.interpolate(k, -4.1, true), None);
        assert_eq!(s.interpolate(k, 32.0, true), None);
    }

    /// At the edges the integer path is the DSP's MAC over the hardware taps: the same value as
    /// running the kernel over a buffer that holds those six samples.
    #[test]
    fn edge_interpolation_uses_the_hardware_taps() {
        let p: Vec<f32> = (0..16).map(|i| (i * i * 7) as f32 / Y_PER_UNIT).collect();
        let s = HwStream {
            pcm: &p,
            history: [50.0, -60.0, 70.0, -80.0].map(|y| y / Y_PER_UNIT),
            loop_points: Some((4, 10)),
        };
        let k = SmpKernel::shared();
        for n in [-4isize, -1, 0, 1, 8, 9] {
            let taps = s.taps(n);
            for integer in [false, true] {
                let want = if integer {
                    k.interpolate_hw(&taps, 2.5)
                } else {
                    k.interpolate(&taps, 2.5)
                };
                assert_eq!(
                    s.interpolate(k, n as f64 + 0.5, integer),
                    want,
                    "n {n} {integer}"
                );
            }
        }
    }

    /// The bit-exact voice model (`smp_voice`, equal to the oracle) preloads the record history
    /// into its one ring, so from its first call (counter 0, engine position `-LEAD`) on it
    /// interpolates exactly the taps this module reads, history included.
    #[test]
    fn taps_match_the_bit_exact_voice_model_from_the_first_position() {
        use crate::piano::smp_unpack::{decode_block, pack_units, FIXED_LPC_COEFFS};
        use crate::piano::smp_voice::SmpVoice;
        let residuals: Vec<i32> = (0..64).map(|i| (i * 37) % 13 - 6).collect();
        let units = pack_units(&residuals, 5);
        let history = [900, -700, 500, -300];
        let pcm: Vec<f32> = decode_block(&units, 5, 2, 64, &mut { history })
            .unwrap()
            .iter()
            .map(|&y| y as f32 / Y_PER_UNIT)
            .collect();
        let stream = HwStream {
            pcm: &pcm,
            history: history.map(|y| y as f32 / Y_PER_UNIT),
            loop_points: None,
        };
        let mut voice = SmpVoice::new(5, FIXED_LPC_COEFFS[2], [i32::MAX; 2]);
        voice.ring[..units.len()].copy_from_slice(&units);
        voice.preload_history(history);
        voice.step_frac = 0x9000_0000;
        let kernel = SmpKernel::shared();
        let mut bus = [0; 2];
        let mut checked = 0;
        for _ in 0..80 {
            let call = voice.call(kernel, &mut bus);
            let n = call.counter as isize - LEAD as isize;
            let taps = stream.taps(n).map(|v| (v * Y_PER_UNIT).round() as i32);
            assert_eq!(
                call.interp,
                kernel.mac_q31(&taps, call.phase_index),
                "n {n}"
            );
            checked += usize::from(n < 0);
        }
        assert!(checked >= LEAD, "lead positions were compared");
    }

    /// The loop seam: the voice model with the wrap of `smp-slew.md` s3 (`F-30 -= F-7`,
    /// `F-24 += F-7`) interpolates what the engine reads at the wrapped position.
    #[test]
    fn taps_match_the_voice_model_across_the_loop_wrap() {
        use crate::piano::sample_loop::wrap;
        use crate::piano::smp_unpack::{pack_units, FIXED_LPC_COEFFS};
        use crate::piano::smp_voice::SmpVoice;
        // Order 0 (no predictor) and residuals of period 16 = the loop length, so the samples
        // before the loop end equal those before the loop start, as in every factory stroke.
        let (ls, le) = (16usize, 32usize);
        let residuals: Vec<i32> = (0..48).map(|i| ((i % 16) * 7) % 11 - 5).collect();
        let mut pcm: Vec<f32> = residuals.iter().map(|&y| y as f32 / Y_PER_UNIT).collect();
        // The file goes on differently after the loop end.
        for v in &mut pcm[le..] {
            *v = -*v + 3.0 / Y_PER_UNIT;
        }
        let stream = HwStream {
            pcm: &pcm,
            history: [0.0; HISTORY],
            loop_points: Some((ls, le)),
        };
        let mut voice = SmpVoice::new(5, FIXED_LPC_COEFFS[0], [i32::MAX; 2]);
        let units = pack_units(&residuals, 5);
        voice.ring[..units.len()].copy_from_slice(&units);
        voice.step_frac = 0x9000_0000;
        let kernel = SmpKernel::shared();
        let mut bus = [0; 2];
        let (mut wrapped, mut seam) = (0usize, 0usize);
        for _ in 0..100 {
            if voice.counter as usize >= le {
                voice.counter -= (le - ls) as u32;
                voice.hist_off = (voice.hist_off + (le - ls) as u32) & 15;
                wrapped += le - ls;
            }
            let call = voice.call(kernel, &mut bus);
            let Some(n) = (call.counter as usize + wrapped).checked_sub(HISTORY) else {
                continue;
            };
            let n = wrap(n as f64, ls, le) as usize;
            let at = n as isize;
            let taps = stream.taps(at).map(|v| (v * Y_PER_UNIT).round() as i32);
            assert_eq!(
                call.interp,
                kernel.mac_q31(&taps, call.phase_index),
                "n {n}"
            );
            seam += usize::from(n + 3 >= le);
        }
        assert!(wrapped >= 2 * (le - ls) && seam > 2, "{wrapped} {seam}");
    }

    /// The history ring the ARM writes for the two voices of Velvet Grand note 60, velocity 100
    /// (`tools/arm_smp_slew_init.py capture`, DM `0xC0500 + 16 v`) is the four words at `+0x14`
    /// and `+0x1C` of two stroke records. Only check values of those words are kept. Returns early
    /// without the factory backup (D20).
    #[test]
    fn record_history_equals_the_arm_history_ring() {
        let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
            return;
        };
        let bytes = archive
            .read_entry(&mut file, "Piano/Grand/Velvet Grand Med 6.1.npno")
            .unwrap();
        let instrument = crate::cbin::piano_sample::NpnoInstrument::parse(&bytes).unwrap();
        let checks: Vec<u64> = instrument
            .strokes
            .iter()
            .map(|s| {
                (s.init_left.iter().chain(&s.init_right))
                    .flat_map(|w| w.to_le_bytes())
                    .fold(0xcbf2_9ce4_8422_2325, |h, b| {
                        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
                    })
            })
            .collect();
        for want in [VOICE_0_HISTORY, VOICE_1_HISTORY] {
            assert!(checks.contains(&want), "{want:#x}");
        }
    }

    /// The data property the loop seam rests on, on Velvet Grand: the four samples before the loop
    /// end equal the four before the loop start (the whole bank is `piano_stream_census`). Returns
    /// early without the factory backup (D20).
    #[test]
    fn factory_loops_repeat_the_history_samples() {
        use crate::cbin::piano_sample::{decode_npno_stroke, NpnoInstrument};
        let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
            return;
        };
        let bytes = archive
            .read_entry(&mut file, "Piano/Grand/Velvet Grand Med 6.1.npno")
            .unwrap();
        let mut looped = 0;
        for stroke in &NpnoInstrument::parse(&bytes).unwrap().strokes {
            let (Some(start), Some(end)) = (stroke.loop_start, stroke.loop_end) else {
                continue;
            };
            let (left, right) = decode_npno_stroke(stroke, &bytes).unwrap();
            for pcm in std::iter::once(left).chain(right) {
                let [a, b] = [start, end].map(|at| &pcm[at as usize - HISTORY..at as usize]);
                assert_eq!(a, b);
                looped += 1;
            }
        }
        assert_eq!(looped, 978);
    }
}
