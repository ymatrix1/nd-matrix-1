//! The absolute scale of the delay's input, opt-in with `FirmwareFx::delay_bus_scale`
//! (`docs/research/fx-delay-bus-and-colour.md` s2).
//!
//! The engine's samples are DAC fractions. The firmware delay reads a bus that is still in front
//! of one word of its unit, the master word and the DAC doubling, so for the same output level its
//! input is `x / (2 * master * word)`, where `x` carries whatever the firmware has in front of its
//! delay: the layer fader on an organ unit, the SMP bus word of `--firmware-piano-fx1` on a piano
//! unit. The chain applies that gain ahead of the delay (`in_rack_gain`), so a fader move never
//! rescales what the delay line or the reverb already hold. The stage then runs in bus units: the
//! input is scaled up, the output scaled back. Only the level stage's floor and cap, the Analog
//! shaper and the packed line storage can tell the difference.

use super::fw_delay_analog::DelayUnit;
use super::LayerFxChain;
use crate::level_chain::{PIANO_POST_DELAY_WORD, SYNTH_POST_DELAY_WORD};
use crate::organ::output_level::ORGAN_SECOND_GAIN_WORD;
use crate::piano::downstream::FX_MASTER_GAIN_WORD;

impl DelayUnit {
    /// Gain from the delay's dry output to the DAC fraction: the word of the unit behind the
    /// delay, the master word `DM(0xB651A)` and the DAC doubling.
    ///
    /// VERIFIED (v1.66 LLE `boot_log.jsonl` and `FX/core1_sram.bin`,
    /// `tools/verify_fx_drive_delay_bus.py`): exact IEEE-754 word values — synth `3.25`
    /// (`0x40500000`, FX1 rows 7..9), piano `2.5` (`0x40200000`, FX1 rows 5..6), organ `1.3`
    /// (via PNO1 boot mute sentinel `-0.05 * 1.3 = 0xBD851EB8` at `DM(0xB2FF0..1)`), and master
    /// `FX_MASTER_GAIN_WORD` (`0x3E3F1412` at FX1 `DM(0xB651A)`, error `0.0`).
    /// EMPIRICAL (recorded LLE run, `tools/lle_fx_delay_scale.py`, no test reads it): doubling a
    /// word in front of the delay doubles the delay's own input meter; doubling the word behind it
    /// leaves the meter bit-identical and doubles the output. The master word and doubling are D39.
    fn bus_to_dac(self) -> f32 {
        let word = match self {
            Self::Synth => SYNTH_POST_DELAY_WORD,
            Self::Piano => PIANO_POST_DELAY_WORD,
            Self::Organ => ORGAN_SECOND_GAIN_WORD,
        };
        2.0 * f32::from_bits(FX_MASTER_GAIN_WORD) * word
    }
}

impl LayerFxChain {
    /// The gain the chain applies ahead of the delay; `1.0` with the switch off (the mix does it).
    pub(super) fn in_rack_gain(&self) -> f32 {
        if self.firmware_fx.delay_bus_scale {
            self.pre_delay_gain
        } else {
            1.0
        }
    }

    /// Firmware bus value of the delay input per unit of the sample that enters `process_delay`;
    /// `1.0` with the switch off.
    pub(super) fn delay_scale(&self) -> f32 {
        if !self.firmware_fx.delay_bus_scale {
            return 1.0;
        }
        // ASSUMED: the engine's DAC fraction is the hardware's for the same note. Where the
        // native voice level is off (`organ-fx1-bus.md` s5), the delay sees the same offset.
        1.0 / self.delay_unit.bus_to_dac()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn chain(unit: DelayUnit, scaled: bool, line: bool) -> LayerFxChain {
        let mut c = LayerFxChain::new(FS);
        c.delay_unit = unit;
        c.firmware_fx.delay_bus_scale = scaled;
        c.firmware_fx.delay_line = line;
        c.delay_enabled = true;
        c.delay_feedback = 0.8;
        c.delay_mix = 0.5;
        c.delay_filter = super::super::DelayFilterMode::Lp;
        c.delay_time_ms = 20.0;
        c.snap_delay_time(120.0);
        c
    }

    /// A 600 frame burst of level `amp` through the delay.
    fn render(c: &mut LayerFxChain, amp: f32, frames: usize) -> Vec<f32> {
        render_gained(c, amp, 1.0, frames)
    }

    /// [`render`] with the burst multiplied by `gain` after it is made, the order in which
    /// `process_delay` scales its input: both get bit identical samples, so the packed line
    /// quantises them alike on every platform.
    fn render_gained(c: &mut LayerFxChain, amp: f32, gain: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|n| {
                let x = if n < 600 {
                    amp * (n as f32 * 0.2).sin()
                } else {
                    0.0
                };
                c.process_delay(x * gain, x * gain, 120.0, 1.0 / FS)[0]
            })
            .collect()
    }

    #[test]
    fn the_scale_is_one_over_the_gain_behind_the_delay() {
        for (unit, want) in [
            (DelayUnit::Synth, 0.824_46),
            (DelayUnit::Piano, 1.071_80),
            (DelayUnit::Organ, 2.061_15),
        ] {
            let c = chain(unit, true, false);
            assert!((c.delay_scale() - want).abs() < 1e-4, "{}", c.delay_scale());
        }
        assert_eq!(chain(DelayUnit::Organ, false, false).delay_scale(), 1.0);
    }

    #[test]
    fn the_chain_applies_the_gain_only_with_the_switch() {
        let mut c = chain(DelayUnit::Organ, true, false);
        c.pre_delay_gain = 0.25;
        assert_eq!(c.in_rack_gain(), 0.25);
        c.firmware_fx.delay_bus_scale = false;
        assert_eq!(c.in_rack_gain(), 1.0);
    }

    #[test]
    fn a_linear_delay_does_not_hear_the_scale() {
        let a = render(&mut chain(DelayUnit::Organ, false, false), 0.3, 6_000);
        let b = render(&mut chain(DelayUnit::Organ, true, false), 0.3, 6_000);
        for (x, y) in a.iter().zip(&b) {
            assert!((x - y).abs() < 1e-6, "{x} {y}");
        }
    }

    #[test]
    fn the_level_stage_sees_the_scaled_signal() {
        // the same chain with the switch off, fed `k` times louder and scaled back
        let k = chain(DelayUnit::Organ, true, true).delay_scale();
        let got = render(&mut chain(DelayUnit::Organ, true, true), 0.004, 6_000);
        let plain = render(&mut chain(DelayUnit::Organ, false, true), 0.004, 6_000);
        let mut louder = chain(DelayUnit::Organ, false, true);
        let want: Vec<f32> = render_gained(&mut louder, 0.004, k, 6_000)
            .iter()
            .map(|v| v / k)
            .collect();
        assert_eq!(got, want);
        assert!(got.iter().zip(&plain).any(|(x, y)| (x - y).abs() > 1e-5));
    }
}
