//! The firmware `LP24` / `HP24` pair on a layer's chain, at the rate of the layer's FX unit.
//!
//! The routine has no rate word (D314), so its corners follow the rate the unit feeds it. A piano
//! or organ unit runs at `F` = 43,402.34 Hz (the FX rate match). A synth unit hands it 4 frames a
//! call at `2F` ([`super::fw_mod2_unit::UNIT_RATE_HZ`]).
//!
//! Provenance:
//! * VERIFIED: synth unit rate `2F`, piano and organ `F`: the ARM delay time method shifts by 7
//!   or by 6 per unit kind (`tools/fx_delay_unit_rate.py`, `docs/research/fx-unit-rates.md`); the
//!   oracle's `HP24` on a synth unit matches the native port only with its corner an octave up
//!   (`docs/research/amp-types-789.md` s11).
//! * ASSUMED: the converter to and from `2F` (the windowed sinc of [`CanonRate`]) is transparent;
//!   the firmware's own 2:1 step is not identified (D1520).

use super::canon_rate::CanonRate;
use super::fw_mod2_unit::UNIT_RATE_HZ;
use super::*;

impl LayerFxChain {
    /// Whether this chain's `LP24` / `HP24` runs at the synth unit's rate. The synth units are
    /// the chains that call Mod 1 on 4 frames. With the FX rate match off (the legacy per host
    /// frame path) no stage is converted.
    fn fw_lp24_synth_unit(&self) -> bool {
        self.firmware_fx.lp24_unit_rate
            && self.mod1_unit_frames == 4
            && self.fw_rate_match.is_some()
            && CanonRate::fits(self.sample_rate, UNIT_RATE_HZ)
    }

    /// Builds the synth unit's converter ahead of the audio thread.
    pub(super) fn reserve_fw_lp24_rate(&mut self) {
        if self.mod1_unit_frames == 4
            && self.fw_lp24_rate.is_none()
            && CanonRate::fits(self.sample_rate, UNIT_RATE_HZ)
        {
            self.fw_lp24_rate = Some(Box::new(CanonRate::between(self.sample_rate, UNIT_RATE_HZ)));
        }
    }

    /// Runs the firmware LP24 / HP24 pair on `(l, r)` when `firmware_fx.lp24` is on and the amp is
    /// one of them; returns whether it did (the caller then skips the engine biquads).
    pub(super) fn process_fw_lp24(&mut self, l: &mut f32, r: &mut f32) -> bool {
        let mode = match self.amp_cabinet {
            AmpCabinet::LpFilter => fw_lp24::Lp24Mode::Low,
            AmpCabinet::HpFilter => fw_lp24::Lp24Mode::High,
            _ => {
                self.fw_lp24 = None;
                return false;
            }
        };
        if !self.firmware_fx.lp24 {
            self.fw_lp24 = None;
            return false;
        }
        let freq = fw_eq::freq_index(self.eq_mid_freq_hz, self.eq_mid_freq_index);
        let mid = fw_lp24::mid_counts_of_res(self.eq_filter_res);
        match &mut self.fw_lp24 {
            Some(st) if st.mode() == mode => st.set(freq, mid, false),
            slot => {
                *slot = Some(fw_lp24::FwLp24::new(mode, freq, mid));
                if let Some(c) = &mut self.fw_lp24_rate {
                    c.reset();
                }
            }
        }
        let synth = self.fw_lp24_synth_unit();
        if let Some(st) = &mut self.fw_lp24 {
            let f = |f| st.process_frame(f);
            [*l, *r] = if synth {
                // built by `reserve_firmware_stages`; a bare chain builds it on first use
                let fs = self.sample_rate;
                self.fw_lp24_rate
                    .get_or_insert_with(|| Box::new(CanonRate::between(fs, UNIT_RATE_HZ)))
                    .process_frame([*l, *r], f)
            } else if let Some(rm) = &mut self.fw_rate_match {
                rm.process_frame([*l, *r], f)
            } else {
                st.process_frame([*l, *r])
            };
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::fw_lp24::{FwLp24, Lp24Mode};
    use super::*;
    use crate::organ::FIRMWARE_FRAME_RATE_HZ;

    fn chain(cab: AmpCabinet, unit_frames: usize) -> LayerFxChain {
        let mut fx = LayerFxChain::new(48_000.0);
        fx.reverb_model = ReverbModel::Off;
        fx.amp_cabinet = cab;
        fx.eq_mid_freq_hz = 1000.0;
        fx.eq_mid_freq_index = Some(65);
        fx.eq_filter_res = 5.0; // Mid count 0
        fx.firmware_fx = FirmwareFx {
            lp24: true,
            lp24_unit_rate: true,
            ..FirmwareFx::OFF
        };
        fx.mod1_unit_frames = unit_frames;
        fx.set_fx_rate_match(true);
        fx
    }

    /// Steady gain in dB of `f` for a sine of `hz` sampled at `fs`.
    fn gain_db(fs: f64, hz: f64, mut f: impl FnMut([f32; 2]) -> [f32; 2]) -> f64 {
        let (mut s, mut c, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for k in 0..60_000 {
            let ph = std::f64::consts::TAU * hz * f64::from(k) / fs;
            let y = f64::from(f([0.1 * ph.sin() as f32; 2])[0]);
            if k > 20_000 {
                s += y * ph.sin();
                c += y * ph.cos();
                n += 1.0;
            }
        }
        20.0 * (2.0 * (s * s + c * c).sqrt() / n / 0.1).log10()
    }

    #[test]
    fn a_synth_units_pair_has_the_response_of_the_stage_at_twice_the_frame_rate() {
        for (cab, mode) in [
            (AmpCabinet::LpFilter, Lp24Mode::Low),
            (AmpCabinet::HpFilter, Lp24Mode::High),
        ] {
            for (unit_frames, rate) in [(4, 2.0), (2, 1.0)] {
                for hz in [600.0, 1200.0, 2000.0, 4000.0, 8000.0] {
                    let mut bare = FwLp24::new(mode, 65.0, 0.0);
                    let want =
                        gain_db(rate * FIRMWARE_FRAME_RATE_HZ, hz, |x| bare.process_frame(x));
                    let mut fx = chain(cab, unit_frames);
                    let got = gain_db(48_000.0, hz, |x| fx.process_frame(x));
                    // far down the stop band the converters' images set the floor
                    assert!(
                        (want - got).abs() < 0.5 || (want < -50.0 && got < -50.0),
                        "{mode:?} {unit_frames} frames {hz} Hz: stage {want:.2} dB, chain {got:.2} dB"
                    );
                }
            }
        }
    }

    #[test]
    fn a_synth_units_high_pass_sits_an_octave_above_a_piano_units() {
        let at = |frames, hz| {
            let mut fx = chain(AmpCabinet::HpFilter, frames);
            gain_db(48_000.0, hz, |x| fx.process_frame(x))
        };
        for hz in [300.0, 600.0] {
            let (synth, piano) = (at(4, 2.0 * hz), at(2, hz));
            assert!(
                (synth - piano).abs() < 0.5,
                "{hz} Hz: {synth:.2} / {piano:.2}"
            );
        }
    }

    #[test]
    fn with_the_switch_off_a_synth_unit_keeps_the_frame_rate() {
        let at = |frames, on| {
            let mut fx = chain(AmpCabinet::HpFilter, frames);
            fx.firmware_fx.lp24_unit_rate = on;
            gain_db(48_000.0, 600.0, |x| fx.process_frame(x))
        };
        assert!((at(4, false) - at(2, true)).abs() < 1e-9);
        assert!((at(4, true) - at(4, false)).abs() > 6.0);
    }

    #[test]
    fn reserve_builds_the_converter_for_synth_units_only() {
        let mut synth = chain(AmpCabinet::HpFilter, 4);
        synth.reserve_firmware_stages();
        assert!(synth.fw_lp24_rate.is_some());
        let mut piano = chain(AmpCabinet::HpFilter, 2);
        piano.reserve_firmware_stages();
        assert!(piano.fw_lp24_rate.is_none());
    }

    #[test]
    fn a_rebuilt_pair_starts_from_silence() {
        let mut fx = chain(AmpCabinet::LpFilter, 4);
        for _ in 0..1000 {
            fx.process_frame([0.5, 0.5]);
        }
        fx.amp_cabinet = AmpCabinet::HpFilter;
        let first = fx.process_frame([0.0, 0.0]);
        assert!(first[0].abs() < 1e-6, "{first:?}");
    }
}
