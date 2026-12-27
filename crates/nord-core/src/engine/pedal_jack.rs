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

/// Control Pedal Type, in menu order.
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
