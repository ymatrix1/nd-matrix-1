//! The velocity low-pass fields of a `\0sty` chunk: byte `+4` (which filter a voice gets) and
//! bytes `+85..+87` (where its cutoff starts). Research:
//! [sample-vel-filter](../../../../docs/research/sample-vel-filter.md).

use serde::{Deserialize, Serialize};

/// VERIFIED: the filter mode byte; it predicts the DSP's flag word for all 195 factory samples,
/// checked by `tools/sample_vel_lle.py` (`census`).
const MODE: usize = 4;
/// VERIFIED: the cutoff points at keys 40, 64 and 88, checked by `tools/sample_vel_lle.py`
/// (`census`): the coefficient of 114 of 114 filtered factory samples equals the DSP's.
const POINTS: usize = 85;
/// The mode of a chunk too short to hold the fields: no low-pass, EQ band as stored.
const ABSENT: u8 = u8::MAX;

/// The stored velocity low-pass of a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleVelFilter {
    /// Byte `+4`, `0..=6` in the factory library.
    pub mode: u8,
    /// Bytes `+85..+87`.
    pub points: [u8; 3],
}

impl Default for SampleVelFilter {
    fn default() -> Self {
        Self {
            mode: ABSENT,
            points: [127; 3],
        }
    }
}

impl SampleVelFilter {
    /// The fields of `payload`; the default when it ends before them.
    pub fn parse(payload: &[u8]) -> Self {
        match payload.get(POINTS..POINTS + 3) {
            Some(p) => Self {
                mode: payload[MODE],
                points: [p[0], p[1], p[2]],
            },
            None => Self::default(),
        }
    }

    /// One pole low-pass sections of a voice (6 dB per octave each).
    ///
    /// VERIFIED: modes 2 and 5 set one, modes 1 and 4 two (mode 1 as a state variable low-pass
    /// with `q = 2 - f`, whose double pole is the same), mode 0 four (both forms), modes 3 and 6
    /// none. Checked by `tools/sample_vel_lle.py` (`verify`, `census`). ASSUMED: a mode above 6
    /// (none in the factory library) filters nothing.
    pub fn poles(&self) -> u8 {
        match self.mode {
            0 => 4,
            1 | 4 => 2,
            2 | 5 => 1,
            _ => 0,
        }
    }

    /// Whether the DSP also runs the sample's peaking EQ band for this mode.
    ///
    /// VERIFIED: bit 3 of the DSP's flag word is set for modes 3, 4 and 5 only, checked by
    /// `tools/sample_vel_lle.py` (`census`). A chunk without the field keeps the band.
    pub fn eq_band(&self) -> bool {
        matches!(self.mode, 3..=5 | ABSENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_chunk_has_no_low_pass_and_keeps_the_band() {
        let f = SampleVelFilter::parse(&[0; 87]);
        assert_eq!(f, SampleVelFilter::default());
        assert_eq!((f.poles(), f.eq_band()), (0, true));
    }

    #[test]
    fn the_mode_byte_picks_the_poles_and_the_band() {
        let mut c = [0u8; 92];
        c[85..88].copy_from_slice(&[62, 74, 86]);
        let table = [(4, false), (2, false), (1, false), (0, true), (2, true)];
        for (mode, want) in table
            .into_iter()
            .chain([(1, true), (0, false), (0, false)])
            .enumerate()
        {
            c[4] = mode as u8;
            let f = SampleVelFilter::parse(&c);
            assert_eq!((f.poles(), f.eq_band()), want, "mode {mode}");
            assert_eq!(f.points, [62, 74, 86]);
        }
    }
}
