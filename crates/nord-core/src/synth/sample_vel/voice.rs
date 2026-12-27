//! The low-pass of one voice, at the host rate.

use super::law;
use super::tables::SampleVelTable;
use crate::cbin::SampleVelFilter;
use crate::synth::sample_eq::{velocity_weight, FRAME_RATE};

/// Most sections a mode uses.
const MAX_POLES: usize = 4;

/// The velocity low-pass of one `SAMPLES` voice, set at note-on. The section outputs live in a
/// per-voice-slot [`VelState`] of the layer, so that a voice stays under its stack budget.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VoiceVelFilter {
    coefficient: f32,
    poles: u8,
}

/// Section outputs of the left and right channel of one voice slot.
pub(crate) type VelState = [[f32; MAX_POLES]; 2];

/// The pole `1 - c` moved from [`FRAME_RATE`] to `rate`.
///
/// ASSUMED: the firmware has one rate; this keeps the time constant in seconds. At the DSP rate
/// the coefficient is the firmware's. ASSUMED as well: the DSP's one channel law holds for each
/// channel of a stereo sample.
fn at_rate(c: f32, rate: f32) -> f32 {
    1.0 - (1.0 - c).max(0.0).powf(FRAME_RATE / rate.max(1.0))
}

impl VoiceVelFilter {
    /// The sections of `note` (the sounding key, octave included) at the key byte `g`; `no_dyn` is
    /// the SAMPLES No Dyn word. `None` when the sample has no low-pass or it is fully open.
    pub(crate) fn new(
        table: &SampleVelTable,
        filter: &SampleVelFilter,
        note: i32,
        g: u8,
        no_dyn: bool,
        rate: f32,
    ) -> Option<Self> {
        let poles = filter.poles();
        if poles == 0 {
            return None;
        }
        let position = law::position(
            law::floor_at(filter.points, note),
            velocity_weight(g, no_dyn),
        );
        let c = table.at(position);
        (c < 1.0).then(|| Self {
            coefficient: at_rate(c, rate),
            poles,
        })
    }

    /// One sample of channel `ch` (0 left, 1 right).
    ///
    /// VERIFIED: `y += c (x - y)` per section is the DSP's loop `0x124EA8`, checked by
    /// `tools/sample_vel_lle.py` (`verify`).
    #[inline]
    pub(crate) fn process(&self, state: &mut VelState, ch: usize, x: f32) -> f32 {
        let mut v = x;
        for y in &mut state[ch][..usize::from(self.poles)] {
            *y += self.coefficient * (v - *y);
            if !y.is_finite() {
                *y = 0.0;
            }
            v = *y;
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(mode: u8, g: u8, no_dyn: bool, rate: f32) -> Option<VoiceVelFilter> {
        let f = SampleVelFilter {
            mode,
            points: [50, 62, 86],
        };
        VoiceVelFilter::new(&SampleVelTable::synthetic(), &f, 60, g, no_dyn, rate)
    }

    /// Gain of a sine at `hz` in dB.
    fn gain_db(f: VoiceVelFilter, hz: f32, rate: f32) -> f32 {
        let mut state = VelState::default();
        let mut top = 0.0f32;
        for n in 0..(rate as usize / 2) {
            let y = f.process(
                &mut state,
                0,
                (std::f32::consts::TAU * hz * n as f32 / rate).sin(),
            );
            if n > rate as usize / 4 {
                top = top.max(y.abs());
            }
        }
        20.0 * top.log10()
    }

    #[test]
    fn velocity_opens_the_filter_and_no_dyn_opens_it_fully() {
        let soft = gain_db(filter(5, 3, false, 48_000.0).unwrap(), 4_000.0, 48_000.0);
        let hard = gain_db(filter(5, 98, false, 48_000.0).unwrap(), 4_000.0, 48_000.0);
        assert!(hard - soft > 10.0, "{soft} {hard}");
        let full = filter(5, 3, true, 48_000.0).unwrap();
        assert_eq!(
            full.coefficient,
            filter(5, 127, false, 48_000.0).unwrap().coefficient
        );
    }

    #[test]
    fn two_sections_cut_twice_as_much_at_every_host_rate() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let one = gain_db(filter(2, 32, false, rate).unwrap(), 3_000.0, rate);
            let two = gain_db(filter(1, 32, false, rate).unwrap(), 3_000.0, rate);
            let at_dsp = gain_db(
                filter(2, 32, false, FRAME_RATE).unwrap(),
                3_000.0,
                FRAME_RATE,
            );
            assert!((two - 2.0 * one).abs() < 0.2, "{rate}: {one} {two}");
            assert!((one - at_dsp).abs() < 1.0, "{rate}: {one} {at_dsp}");
        }
    }

    #[test]
    fn modes_without_a_low_pass_have_none_and_states_stay_finite() {
        assert!(filter(3, 32, false, 48_000.0).is_none());
        assert!(filter(6, 32, false, 48_000.0).is_none());
        let f = filter(0, 32, false, 48_000.0).unwrap();
        assert_eq!(f.poles, 4);
        let mut state = VelState::default();
        let _ = f.process(&mut state, 0, f32::INFINITY);
        assert!(f.process(&mut state, 0, 0.0).is_finite());
        assert!(f.process(&mut state, 1, 1.0) < 1.0);
    }
}
