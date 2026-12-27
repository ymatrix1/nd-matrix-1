//! The voicing of the Amp stand-in (`drive_fallback.rs`, D1371): per Amp model one peak ahead of
//! the `tanh` stage and, behind it, two high passes, three peaks and a low pass, in place of the
//! engine's biquad cabinet. With the OS update file nothing here runs.
//!
//! EMPIRICAL: the numbers of [`VOICINGS`] and the four law scalars of each Amp model are least
//! squares fits of the RMS level in dB against this emulator's own render **with** the v1.66 file
//! (no hardware clip): sine tones from 41 Hz to 10.5 kHz, two bass register chords, a two tone, a
//! chord, a struck note and pink noise at -42 to -6 dBFS RMS and drive 0 to 1, then rounded. No
//! firmware word or table is used. The filters are a level match, not the cabinet's measured
//! response. Error per model: module docs of `drive_fallback.rs`, checked by
//! `tests/amp_fallback_level.rs`.

use super::biquad::{Biquad, BiquadKind};
use super::tables::EQ_SHELF_Q;

/// `(Hz, Q, dB)` of a peak section.
type Peak = (f32, f32, f32);

/// The filters of one Amp model.
struct Voicing {
    /// Ahead of the saturation.
    pre: Peak,
    /// `(Hz, Q)` of the two high passes.
    high_pass: [(f32, f32); 2],
    peaks: [Peak; 3],
    /// Hz of the low pass.
    low_pass: f32,
}

/// EMPIRICAL (module docs): Amp types 1 ..= 6 (Twin, Twin II, JC, JC II, Small, Small II).
const VOICINGS: [Voicing; 6] = [
    Voicing {
        pre: (584.0, 0.51, -4.0),
        high_pass: [(58.3, 0.48), (19.3, 3.00)],
        peaks: [
            (961.0, 1.26, -21.5),
            (3_390.0, 0.55, 9.7),
            (229.0, 7.99, -9.4),
        ],
        low_pass: 4_920.0,
    },
    Voicing {
        pre: (5_290.0, 8.00, 3.9),
        high_pass: [(97.3, 0.97), (42.0, 2.97)],
        peaks: [
            (730.0, 3.60, -20.1),
            (2_840.0, 0.56, 17.5),
            (1_790.0, 0.43, -7.4),
        ],
        low_pass: 4_330.0,
    },
    Voicing {
        pre: (159.0, 0.40, -22.0),
        high_pass: [(46.7, 1.96), (83.6, 0.40)],
        peaks: [
            (55.4, 2.57, 20.0),
            (142.0, 0.68, 10.4),
            (3_730.0, 2.58, 12.9),
        ],
        low_pass: 8_050.0,
    },
    Voicing {
        pre: (1_420.0, 1.77, 5.5),
        high_pass: [(59.0, 0.97), (14.9, 1.49)],
        peaks: [
            (3_540.0, 3.16, 14.7),
            (418.0, 0.91, -6.7),
            (62.5, 1.45, -3.2),
        ],
        low_pass: 6_760.0,
    },
    Voicing {
        pre: (147.0, 0.75, -2.9),
        high_pass: [(201.0, 1.84), (41.1, 2.39)],
        peaks: [
            (312.0, 5.09, -21.2),
            (4_990.0, 3.72, 9.3),
            (184.0, 1.64, -11.4),
        ],
        low_pass: 4_930.0,
    },
    Voicing {
        pre: (48.1, 0.40, -24.0),
        high_pass: [(101.0, 0.41), (101.0, 0.41)],
        peaks: [
            (269.0, 7.49, -2.0),
            (4_440.0, 1.10, 12.6),
            (132.0, 0.78, -8.9),
        ],
        low_pass: 1_840.0,
    },
];

/// Sections behind the saturation.
const POST: usize = 6;

/// Filter state of one chain's stand-in. Inline and `Copy`: building it does not allocate.
#[derive(Debug, Clone, Copy)]
pub(super) struct FallbackEq {
    kind: u8,
    sample_rate: f32,
    pre: Biquad,
    post: [Biquad; POST],
}

fn section(kind: BiquadKind, hz: f32, fs: f32, q: f32, db: f32) -> Biquad {
    let mut b = Biquad::identity();
    b.set(kind, hz, fs, q, db);
    b
}

fn run(b: &mut Biquad, frame: [f32; 2]) -> [f32; 2] {
    [b.process(0, frame[0]), b.process(1, frame[1])]
}

impl FallbackEq {
    /// Silent filters of Amp type `kind` (`1 ..= 6`).
    pub(super) fn new(kind: u8, sample_rate: f32) -> Option<Self> {
        let v = VOICINGS.get(usize::from(kind).checked_sub(1)?)?;
        let fs = sample_rate;
        let peak = |(hz, q, db): Peak| section(BiquadKind::Peak, hz, fs, q, db);
        let high = |(hz, q): (f32, f32)| section(BiquadKind::HighPass, hz, fs, q, 0.0);
        let [h1, h2] = v.high_pass;
        let [p1, p2, p3] = v.peaks;
        Some(Self {
            kind,
            sample_rate,
            pre: peak(v.pre),
            post: [
                high(h1),
                high(h2),
                peak(p1),
                peak(p2),
                peak(p3),
                section(BiquadKind::LowPass, v.low_pass, fs, EQ_SHELF_Q, 0.0),
            ],
        })
    }

    /// Whether these are the filters of `kind` at `sample_rate`.
    pub(super) fn matches(&self, kind: u8, sample_rate: f32) -> bool {
        self.kind == kind && self.sample_rate == sample_rate
    }

    /// The section ahead of the saturation.
    #[inline]
    pub(super) fn pre(&mut self, frame: [f32; 2]) -> [f32; 2] {
        run(&mut self.pre, frame)
    }

    /// The sections behind it.
    #[inline]
    pub(super) fn post(&mut self, frame: [f32; 2]) -> [f32; 2] {
        self.post.iter_mut().fold(frame, |f, b| run(b, f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_is_stable_at_every_host_rate() {
        for kind in 1..=6u8 {
            for fs in [22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
                let mut eq = FallbackEq::new(kind, fs).unwrap();
                assert!(eq.matches(kind, fs) && !eq.matches(kind, fs + 1.0));
                let mut tail = [0.0f32; 2];
                for n in 0..(2.0 * fs) as usize {
                    let x = f32::from(u8::from(n == 0));
                    let pre = eq.pre([x, -x]);
                    tail = eq.post(pre);
                    assert!(tail[0].is_finite() && tail[1].is_finite(), "{kind} {fs}");
                }
                assert!(tail[0].abs() < 1e-3, "{kind} {fs}: rings at {tail:?}");
            }
        }
        assert!(FallbackEq::new(0, 48_000.0).is_none() && FallbackEq::new(7, 48_000.0).is_none());
    }
}
