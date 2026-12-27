//! Link between the organ's vibrato setting and the firmware bank's vibrato-enable level.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.4. Research: `docs/research/arm-organ-messages.md`
//! section 7, `docs/research/organ-tone-source.md` section 2.

use super::types::ScannerMode;
use serde::{Deserialize, Serialize};

/// Vibrato-enable level the ARM routine `0xC022D9F0(this, level)` receives.
///
/// VERIFIED: level 1 programs the detuned increment table and the stereo-blend gains, levels
/// 0, 2 and 3 the exact table and copy-0-on-both-lanes gains (`tools/arm_bank.py`). Which
/// levels occur on the instrument is not known; the organ handler stores `(value == 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VibratoLevel(pub u8);

impl VibratoLevel {
    /// The level that selects the detuned table.
    pub const DETUNED: Self = Self(1);

    /// `true` for the level that selects the detuned table and the stereo-blend gains.
    pub fn detuned(self) -> bool {
        self == Self::DETUNED
    }
}

/// Level for the organ's scanner setting: any vibrato or chorus mode is "vibrato enabled" (1),
/// `Off` is level 0.
///
/// ASSUMED (listing read; only the call sites are repeatable, `tools/organ_tone_source.py
/// callers`): the ARM passes the layer's vibrato-enable byte (`Edt_Org_Preset_kVibratoEnable`,
/// `(value == 1)`) to the bank programmer as the level (`0xC01209C4`, `0xC0120C60`,
/// `docs/research/organ-bleed-click.md` section 5); the type ids never reach the bank.
/// ASSUMED: the preset decoder's `ScannerMode::Off` versus `V1..C3`
/// (`cbin::organ_preset::scanner_mode`) is that byte.
pub fn level_for_scanner(mode: ScannerMode) -> VibratoLevel {
    if mode == ScannerMode::Off {
        VibratoLevel(0)
    } else {
        VibratoLevel::DETUNED
    }
}

/// How the organ's bank table and lane gains are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VibratoLink {
    /// Firmware behaviour (default): the vibrato-enable level follows `scanner_mode`
    /// ([`level_for_scanner`]; `detuned_copies` forces level 1), the group gains ramp with the
    /// VERIFIED one-pole smoother and the two lanes go to the stereo path.
    /// Check: `tools/organ_oracle_audio.py verify` (smoother).
    #[default]
    Firmware,
    /// Previous behaviour: `detuned_copies` alone selects the table, the gains apply instantly
    /// as a mono mean (`vibrato_bank::copy_weights`), the organ stays mono until the rotary.
    Manual,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_level_one_is_detuned() {
        assert!(VibratoLevel(1).detuned());
        for l in [0, 2, 3, 255] {
            assert!(!VibratoLevel(l).detuned());
        }
    }

    #[test]
    fn scanner_modes_map_to_levels() {
        assert_eq!(level_for_scanner(ScannerMode::Off), VibratoLevel(0));
        for m in [
            ScannerMode::V1,
            ScannerMode::V2,
            ScannerMode::V3,
            ScannerMode::C1,
            ScannerMode::C2,
            ScannerMode::C3,
        ] {
            assert!(level_for_scanner(m).detuned(), "{m:?}");
        }
        assert_eq!(VibratoLink::default(), VibratoLink::Firmware);
    }

    /// The two calls of the bank programmer `0xC022D9F0` in the organ apply (`0xC01209C4`,
    /// `0xC0120C60`) are `bl` instructions to it.
    #[test]
    fn the_organ_apply_calls_the_bank_programmer() {
        use super::super::vox_data::{arm_code_v166, code_word};
        let Some(code) = arm_code_v166() else { return };
        for at in [0x12_09C4, 0x12_0C60] {
            let w = code_word(&code, at);
            assert_eq!(w >> 24, 0xEB, "bl at {at:#x}");
            let target = at as i64 + 8 + i64::from(((w << 8) as i32) >> 6);
            assert_eq!(target, 0x22_D9F0);
        }
    }

    /// The handler of `Edt_Org_Preset_kVibratoEnable` stores `value == 1`
    /// (`0xC011CBA8..0xC011CBB4`: `sub r2, r2, #1`, `clz r2, r2`, `lsr r2, r2, #5`).
    #[test]
    fn the_vibrato_enable_byte_is_value_equals_one() {
        use super::super::vox_data::{arm_code_v166, code_word};
        let Some(code) = arm_code_v166() else { return };
        let value = level_for_scanner(ScannerMode::V1).0;
        let sub = code_word(&code, 0x11_CBA8);
        assert_eq!(sub, 0xE242_2000 | u32::from(value), "sub r2, r2, #1");
        assert_eq!(
            code_word(&code, 0x11_CBB0) & 0x0FFF_0FF0,
            0x016F_0F10,
            "clz"
        );
        assert_eq!(
            code_word(&code, 0x11_CBB4) & 0x0FEF_0FF0,
            0x01A0_02A0,
            "lsr #5"
        );
    }
}
