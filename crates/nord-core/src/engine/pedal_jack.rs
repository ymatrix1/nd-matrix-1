//! Control Pedal Type (Pedal menu page 1): what the firmware does with the jack reading.
//!
//! VERIFIED (ARM, OS v1.66, `tools/arm_analog_laws.py check`): the menu value picks a pedal
//! sub-type, and the converter has one linear law for every sub-type except the one of Nord SP-2.
//! The other types differ only in how the jack is wired, which a normalised CC does not carry.
//! The Swell Pedal Type list has no SP-2, so it needs no engine state at all.
//! `docs/research/panel-analog-inputs.md` s8.

/// VERIFIED: SP-2 input scale = the factor 272 of the converter at `0xC0071BE8` (OS v1.66),
/// checked by `tools/arm_analog_laws.py check`, 0 inputs differ.
const SP2_SCALE: f32 = 272.0;
/// VERIFIED: the 8 bit full scale of the converter at `0xC0071BE8`, checked by
/// `tools/arm_analog_laws.py check`, 0 inputs differ.
const FULL_SCALE: f32 = 255.0;
/// VERIFIED: the converter at `0xC0071BE8` (OS v1.66) multiplies the sample by `(64 + g) / 64`,
/// `g` 0 to 9 for menu GAIN 1 to 10 (handlers `0xC0107C4C`, `0xC01072DC`), checked by
/// `tools/arm_analog_laws.py check`, 0 inputs differ.
const GAIN_BASE: f32 = 64.0;

/// The factor menu GAIN `gain` (1 to 10) puts on the pedal sample: exactly 1 at gain 1.
/// A host value between two settings is interpolated (ASSUMED).
pub fn gain_factor(gain: f32) -> f32 {
    (GAIN_BASE - 1.0 + gain.clamp(1.0, 10.0)) / GAIN_BASE
}

/// The travel `0..=1` after the factor, saturating at full scale.
///
/// ASSUMED: the converter's reference sample is the full-scale reading without GAIN.
pub fn scale_sample(travel: f32, factor: f32) -> f32 {
    (travel * factor).clamp(0.0, 1.0)
}

/// Control Pedal Type, in menu order.
///
/// VERIFIED (OS v1.66 `bank0_CODE.bin` tables `0xC02C3034` / `0xC02C3074` and
/// `docs/research/arm-edit-params.csv`, checked by `tools/verify_midi_menu_pedal_jack.py`):
/// Control has 6 entries `Nord EP`, `Roland EV7`, `Yamaha FC7`, `Korg`, `Fatar SL`, `Nord SP-2`
/// (default index 0); Swell has the first 5 without SP-2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlPedalType {
    #[default]
    NordEp,
    RolandEv7,
    YamahaFc7,
    Korg,
    FatarSl,
    NordSp2,
}

impl ControlPedalType {
    /// The type of menu entry `index`; out of range reads as the last entry.
    pub fn from_index(index: usize) -> Self {
        [
            Self::NordEp,
            Self::RolandEv7,
            Self::YamahaFc7,
            Self::Korg,
            Self::FatarSl,
        ]
        .get(index)
        .copied()
        .unwrap_or(Self::NordSp2)
    }

    /// The pedal travel `0..=1` after the type. SP-2 gives 0 up to 1/16 of the travel and is
    /// linear from there to 1; every other type returns the value unchanged (bit-identical).
    ///
    /// ASSUMED: an incoming `CC11` stands for the travel the jack would read.
    pub fn condition(self, travel: f32) -> f32 {
        match self {
            Self::NordSp2 => {
                ((SP2_SCALE * travel - (SP2_SCALE - FULL_SCALE)) / FULL_SCALE).clamp(0.0, 1.0)
            }
            _ => travel,
        }
    }

    /// [`Self::condition`] with the GAIN factor on the jack sample, as the firmware does. The
    /// SP-2 sample falls as the pedal is pressed (ASSUMED, from the inversion of its law), so
    /// GAIN makes that pedal read lower; every other type reads higher.
    pub fn condition_with_gain(self, travel: f32, factor: f32) -> f32 {
        if factor == 1.0 {
            return self.condition(travel);
        }
        match self {
            Self::NordSp2 => self.condition(1.0 - scale_sample(1.0 - travel, factor)),
            _ => scale_sample(travel, factor),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Stage4Engine;

    const TYPES: [ControlPedalType; 6] = [
        ControlPedalType::NordEp,
        ControlPedalType::RolandEv7,
        ControlPedalType::YamahaFc7,
        ControlPedalType::Korg,
        ControlPedalType::FatarSl,
        ControlPedalType::NordSp2,
    ];

    #[test]
    fn menu_indices_give_the_types_in_order() {
        for (i, t) in TYPES.iter().enumerate() {
            assert_eq!(ControlPedalType::from_index(i), *t);
        }
        assert_eq!(ControlPedalType::from_index(99), ControlPedalType::NordSp2);
        assert_eq!(ControlPedalType::default(), ControlPedalType::NordEp);
    }

    #[test]
    fn every_type_but_sp2_returns_the_value() {
        for t in &TYPES[..5] {
            for cc in 0..=127u8 {
                let v = f32::from(cc) / 127.0;
                assert_eq!(t.condition(v).to_bits(), v.to_bits());
            }
        }
    }

    /// The integer law of the converter for the SP-2 sub-type at gain 0 and reference 255, the
    /// sample falling as the pedal is pressed.
    #[test]
    fn sp2_follows_the_converter_within_one_step() {
        for raw in 0..=255u32 {
            let firmware = ((255 - (raw * 272 / 255).min(255)) >> 1).min(127);
            let travel = 1.0 - raw as f32 / FULL_SCALE;
            let ours = ControlPedalType::NordSp2.condition(travel) * 127.0;
            assert!((ours - firmware as f32).abs() <= 1.0, "raw {raw}: {ours}");
        }
    }

    /// The integer law of the converter at every menu GAIN, reference 255, compared at its
    /// 8 bit step before the final `>> 1` (two truncations, so two steps).
    #[test]
    fn gain_follows_the_converter_within_two_8_bit_steps() {
        for g in 0..10u32 {
            let k = gain_factor((g + 1) as f32);
            for raw in 0..=255u32 {
                let x = raw * (g + 64);
                let level = if x >= 0x3FC0 { 255 } else { x >> 6 };
                let sp2 = 255 - (level * 272 / 255).min(255);
                let up = raw as f32 / FULL_SCALE;
                let ours = ControlPedalType::NordEp.condition_with_gain(up, k) * FULL_SCALE;
                assert!(
                    (ours - level as f32).abs() <= 2.0,
                    "g {g} raw {raw}: {ours}"
                );
                let ours = ControlPedalType::NordSp2.condition_with_gain(1.0 - up, k) * FULL_SCALE;
                assert!(
                    (ours - sp2 as f32).abs() <= 2.0,
                    "SP-2 g {g} raw {raw}: {ours}"
                );
            }
        }
    }

    #[test]
    fn gain_1_is_bit_identical_and_gain_10_is_73_over_64() {
        assert_eq!(gain_factor(1.0), 1.0);
        assert_eq!(gain_factor(10.0), 73.0 / 64.0);
        for t in TYPES {
            for cc in 0..=127u8 {
                let v = f32::from(cc) / 127.0;
                assert_eq!(
                    t.condition_with_gain(v, 1.0).to_bits(),
                    t.condition(v).to_bits()
                );
            }
        }
    }

    #[test]
    fn the_engine_control_pedal_goes_through_the_type() {
        let mut e = Stage4Engine::new(44_100.0);
        e.set_control_pedal(0.05);
        assert_eq!(e.morph_controllers.control_pedal, 0.05);
        e.pedals.control_type = ControlPedalType::NordSp2;
        e.set_control_pedal(0.05);
        assert_eq!(e.morph_controllers.control_pedal, 0.0);
        e.set_control_pedal(1.0);
        assert_eq!(e.morph_controllers.control_pedal, 1.0);
    }
}
