//! Per-voice phase state and resampler for an [`FmProgram`] (fixed at the native `F_SY` rate), so
//! a polyphonic `SynthLayer` voice can read it at an arbitrary host sample rate.
//!
//! Only the phase accumulators and the resampler ring live here (TD-05: a tiny, `Copy` value per
//! voice); the 361-word table and the P / ARM words are the layer-constant [`FmProgram`], passed
//! in by reference on every call instead of duplicated per voice.
//!
//! VERIFIED: at `host_rate == F_SY` the linear interpolation fraction is always `0.0`, so
//! [`FmVoiceStream::next_sample`] reproduces [`fm_stage1`] / [`fm_stage2`] sample for sample (test
//! `at_the_native_rate_the_stream_reproduces_the_stage_exactly`). EMPIRICAL / ASSUMED at any other
//! rate: the firmware never resamples this stage (it drives the DSP's own fixed-rate DAC), so
//! linear interpolation here is a reasonable, unverified stand-in with no hardware or LLE
//! measurement behind it yet (`docs/research/fm-banks-1-2.md` s9, D294).

use super::voice::F_SY;
use super::{fm_stage1, fm_stage2, FmInputs, FmState, FmTable};

/// Native-rate samples buffered ahead of the read cursor. Four [`fm_stage1`] / [`fm_stage2`]
/// samples land at once; `16` keeps two blocks of slack at host rates far from `F_SY` (8 kHz ..
/// 192 kHz) without ever overflowing (checked by `a_wide_span_of_host_rates_never_overflows_the_ring`).
const RING_CAP: usize = 16;

/// Per-voice phase state and resampler of an [`FmProgram`]. `Copy`, fixed size (no table), so it
/// fits a polyphonic voice slot without allocating or blowing the voice's stack-footprint budget.
#[derive(Debug, Clone, Copy)]
pub struct FmVoiceStream {
    ty: u8,
    state: FmState,
    ring: [[f32; 2]; RING_CAP],
    /// Valid samples currently queued, oldest at `head`.
    len: usize,
    head: usize,
    /// Fractional position between `ring[head]` and `ring[head + 1]`, native-sample units.
    frac: f32,
}

impl FmVoiceStream {
    /// A fresh phase state for strip type `ty` ([`FmProgram::select`]'s type); the ring starts
    /// empty and fills on first use.
    pub fn new(ty: u8) -> Self {
        Self {
            ty,
            state: FmState::default(),
            ring: [[0.0; 2]; RING_CAP],
            len: 0,
            head: 0,
            frac: 0.0,
        }
    }

    fn push_block(&mut self, inp: &FmInputs, table: &FmTable) {
        debug_assert!(self.len + 4 <= RING_CAP, "ring overflow");
        let out = match self.ty {
            49 | 53 => fm_stage1(&mut self.state, inp, table),
            _ => fm_stage2(&mut self.state, inp, table),
        };
        for s in out {
            let idx = (self.head + self.len) % RING_CAP;
            self.ring[idx] = s;
            self.len += 1;
        }
    }

    fn pop_front(&mut self) -> [f32; 2] {
        let v = self.ring[self.head];
        self.head = (self.head + 1) % RING_CAP;
        self.len -= 1;
        v
    }

    /// One sample pair (L, R) at `host_rate` Hz, linearly interpolated from the native `F_SY`
    /// stream of `program`'s stage (`inp` carries this voice's note, see
    /// [`FmProgram::inputs_at`]). `host_rate` must be positive and finite; a non-finite or
    /// non-positive rate reads as `F_SY` (no resampling) rather than looping or panicking.
    pub fn next_sample(&mut self, inp: &FmInputs, table: &FmTable, host_rate: f32) -> (f32, f32) {
        let rate = if host_rate.is_finite() && host_rate > 0.0 {
            host_rate
        } else {
            F_SY as f32
        };
        while self.len < 2 {
            self.push_block(inp, table);
        }
        let a = self.ring[self.head];
        let b = self.ring[(self.head + 1) % RING_CAP];
        let out = (
            a[0] + (b[0] - a[0]) * self.frac,
            a[1] + (b[1] - a[1]) * self.frac,
        );
        self.frac += F_SY as f32 / rate;
        while self.frac >= 1.0 {
            self.frac -= 1.0;
            self.pop_front();
            if self.len < 2 {
                self.push_block(inp, table);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::FmProgram;
    use super::*;

    fn program() -> FmProgram {
        FmProgram::select(1, 0, 8).expect("FM-H 8")
    }

    #[test]
    fn at_the_native_rate_the_stream_reproduces_the_stage_exactly() {
        let p = program();
        let inp = p.inputs_at(60.0);
        let mut direct_state = FmState::default();
        let mut stream = FmVoiceStream::new(p.ty);
        for _ in 0..20 {
            for want in fm_stage1(&mut direct_state, &inp, &p.table) {
                let got = stream.next_sample(&inp, &p.table, F_SY as f32);
                assert_eq!((want[0], want[1]), got);
            }
        }
    }

    #[test]
    fn output_is_finite_at_common_host_rates() {
        let p = program();
        let inp = p.inputs_at(60.0);
        for rate in [44_100.0f32, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
            let mut s = FmVoiceStream::new(p.ty);
            for _ in 0..2000 {
                let (l, r) = s.next_sample(&inp, &p.table, rate);
                assert!(l.is_finite() && r.is_finite(), "rate {rate}");
            }
        }
    }

    #[test]
    fn a_wide_span_of_host_rates_never_overflows_the_ring() {
        // 8 kHz is the engine's own floor (`SynthLayer::new` clamps the sample rate there); well
        // above F_SY is a safety margin, not a real host rate.
        let p = program();
        let inp = p.inputs_at(60.0);
        for rate in [8_000.0f32, 11_025.0, 22_050.0, 384_000.0] {
            let mut s = FmVoiceStream::new(p.ty);
            for _ in 0..500 {
                s.next_sample(&inp, &p.table, rate);
                assert!(s.len <= RING_CAP, "rate {rate} len {}", s.len);
            }
        }
    }

    #[test]
    fn a_non_finite_or_non_positive_rate_falls_back_to_f_sy_instead_of_panicking() {
        let p = program();
        let inp = p.inputs_at(60.0);
        let mut s = FmVoiceStream::new(p.ty);
        for bad in [0.0f32, -48_000.0, f32::NAN, f32::INFINITY] {
            let (l, r) = s.next_sample(&inp, &p.table, bad);
            assert!(l.is_finite() && r.is_finite(), "{bad}");
        }
    }

    #[test]
    fn changing_the_note_between_calls_changes_the_audio_without_resetting_the_queue() {
        let p = program();
        let mut s = FmVoiceStream::new(p.ty);
        let inp60 = p.inputs_at(60.0);
        let before: Vec<(f32, f32)> = (0..8)
            .map(|_| s.next_sample(&inp60, &p.table, 48_000.0))
            .collect();
        let inp72 = p.inputs_at(72.0);
        let after: Vec<(f32, f32)> = (0..8)
            .map(|_| s.next_sample(&inp72, &p.table, 48_000.0))
            .collect();
        assert_ne!(before, after);
        assert!(after.iter().all(|(l, r)| l.is_finite() && r.is_finite()));
    }
}
