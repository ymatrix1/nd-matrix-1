//! The firmware Mod 2 stages at the DSP frame rate, behind the rate converter
//! (`FirmwareFx::mod2_fw_rate`, on by default since D1467, `--legacy-mod2-fw-rate`).
//!
//! Without the switch a stage runs at the chain rate and only its delays and LFO increments are
//! rescaled; the filters, all-passes and smoothing words stay, so at 48 kHz their corners sit
//! 1.106 times high (`SPIN` keeps its delay words unscaled too). With it every word runs as the firmware holds it, at `F` = 43,402.34 Hz, and
//! the whole layer signal goes through [`super::RateMatch`] (36 frames, about 0.8 ms, as the amp).
//!
//! VERIFIED: at `F` the stages equal the SHARC routines word for word (their golden tests);
//! the response at 48 kHz is measured in `docs/research/fx-mod2-fw-rate.md`.
//! A synth layer on the synth unit's words (`FirmwareFx::mod2_unit_words`) takes no part: those
//! stages have their own converter, to twice `F` (`fw_mod2_unit.rs`).
//! ASSUMED: the converter is transparent enough for the comparison with the hardware.
//!
//! Check: `the_second_phaser_routine_matches_the_firmware_model`.

use super::modulation::Mod2Live;
use super::{fw_mod2_unit, LayerFxChain};

/// The DSP frame rate `F`.
const STAGE_RATE_HZ: f32 = crate::organ::FIRMWARE_FRAME_RATE_HZ as f32;

impl LayerFxChain {
    /// Whether Mod 2 plays the synth unit's words (`FirmwareFx::mod2_unit_words`). The synth
    /// units are the chains that call Mod 1 on 4 frames.
    pub(super) fn mod2_synth_unit(&self) -> bool {
        self.firmware_fx.mod2_unit_words
            && self.mod1_unit_frames == 4
            && fw_mod2_unit::supports(self.sample_rate)
    }

    /// The firmware Mod 2 stages (`FirmwareFx::mod2`): `None` unless the program is `kFx2Type` 0
    /// to 11 with its raw values (engine path otherwise).
    pub(super) fn process_fw_mod2(&mut self, l: f32, r: f32) -> Option<[f32; 2]> {
        self.mod2_type_raw.filter(|&ty| ty <= 11)?;
        self.mod2_rate_raw?;
        let matched =
            self.firmware_fx.mod2_fw_rate && !self.mod2_synth_unit() && self.fw_mod2_rm.is_some();
        let fs = if matched {
            STAGE_RATE_HZ
        } else {
            self.sample_rate
        };
        if fs != self.fw_mod2_fs {
            // the switch moved: rebuild the stage for its rate and drop the converter's history
            self.fw_mod2_fs = fs;
            self.fw_mod2_live = Mod2Live::None;
            if let Some(rm) = self.fw_mod2_rm.as_mut() {
                rm.reset();
            }
        }
        if !matched {
            return self.process_fw_mod2_at(l, r, fs);
        }
        let mut rm = self.fw_mod2_rm.take()?;
        let out = rm.process_frame([l, r], |x| {
            // types 0 to 11 all have a stage; never panic on the audio path
            self.process_fw_mod2_at(x[0], x[1], fs).unwrap_or(x)
        });
        self.fw_mod2_rm = Some(rm);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FirmwareFx, LayerFxChain, Mod2Type};
    use super::STAGE_RATE_HZ;
    use std::f32::consts::TAU;

    fn chain(fs: f32, ty: u8, fw_rate: bool) -> LayerFxChain {
        let mut fx = LayerFxChain::new(48_000.0);
        fx.sample_rate = fs;
        fx.firmware_fx = FirmwareFx {
            mod2: true,
            mod2_fw_rate: fw_rate,
            ..FirmwareFx::OFF
        };
        fx.mod2_type = Mod2Type::Vibe;
        fx.mod2_type_raw = Some(ty);
        fx.mod2_rate_raw = Some(0);
        fx.mod2_amount = 0.0;
        fx
    }

    /// Gain at `hz` of the chain running at `fs`, over half a second after half a second.
    fn gain(fs: f32, ty: u8, fw_rate: bool, hz: f32) -> f32 {
        let mut fx = chain(fs, ty, fw_rate);
        let half = (fs / 2.0) as usize;
        let mut power = 0.0f64;
        for i in 0..2 * half {
            let x = 0.25 * (TAU * hz * i as f32 / fs).sin();
            let [l, _] = fx.process_mod2(x, x, 1.0 / fs);
            if i >= half {
                power += f64::from(l) * f64::from(l);
            }
        }
        (power / half as f64).sqrt() as f32 / (0.25 * std::f32::consts::FRAC_1_SQRT_2)
    }

    #[test]
    fn at_48_khz_the_response_in_hertz_is_the_one_at_the_frame_rate() {
        let db = |g: f32| 20.0 * g.max(1e-6).log10();
        // the Phaser's notches and the Vibe's all-passes and filters, both still (rate 0)
        let points = [(0, 200.0), (0, 300.0), (6, 500.0), (6, 6000.0)];
        let (mut matched, mut plain) = (0.0f32, 0.0f32);
        for (ty, hz) in points {
            let want = db(gain(STAGE_RATE_HZ, ty, false, hz));
            matched = matched.max((db(gain(48_000.0, ty, true, hz)) - want).abs());
            plain = plain.max((db(gain(48_000.0, ty, false, hz)) - want).abs());
        }
        assert!(matched < 0.1, "behind the converter: {matched} dB off");
        assert!(plain > 5.0, "without it: {plain} dB off");
    }

    #[test]
    fn moving_the_switch_rebuilds_the_stage_and_every_type_stays_bounded() {
        for ty in 0..=11u8 {
            let mut fx = chain(48_000.0, ty, false);
            fx.mod2_amount = 0.8;
            for (round, fw_rate) in [false, true, false].into_iter().enumerate() {
                fx.firmware_fx.mod2_fw_rate = fw_rate;
                let mut peak = 0.0f32;
                for i in 0..4_000 {
                    let x = 0.3 * (i as f32 * 0.07).sin();
                    let y = fx.process_mod2(x, x, 1.0 / 48_000.0);
                    peak = peak.max(y[0].abs()).max(y[1].abs());
                }
                assert!(peak > 0.01 && peak < 4.0, "type {ty} round {round}: {peak}");
                let want = if fw_rate { STAGE_RATE_HZ } else { 48_000.0 };
                assert_eq!(fx.fw_mod2_fs, want);
            }
        }
    }

    #[test]
    fn a_synth_unit_layer_does_not_nest_the_two_converters() {
        let out = |fw_rate: bool| -> Vec<[f32; 2]> {
            let mut fx = chain(48_000.0, 6, fw_rate);
            fx.firmware_fx.mod2_unit_words = true;
            fx.mod1_unit_frames = 4;
            fx.mod2_amount = 0.8;
            (0..4_000)
                .map(|i| {
                    let x = 0.3 * (i as f32 * 0.07).sin();
                    fx.process_mod2(x, x, 1.0 / 48_000.0)
                })
                .collect()
        };
        assert_eq!(out(true), out(false));
    }

    #[test]
    fn the_switch_is_on_by_default_and_types_without_a_stage_stay_on_the_engine() {
        for fx in [FirmwareFx::DEFAULT, FirmwareFx::ALL] {
            assert!(fx.mod2_fw_rate);
        }
        let mut fx = chain(48_000.0, 12, true);
        assert_eq!(fx.process_fw_mod2(0.5, 0.5), None);
    }
}
