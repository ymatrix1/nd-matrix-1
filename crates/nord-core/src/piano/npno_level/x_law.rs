//! The velocity attenuation word `X` of a voice: the Dyn Comp pair and the harpsichord shift.

use super::super::velocity_curve::x_from_position_dyn;
use super::fw_facts::CLASS_HARPSICHORD;

/// What changes `X` besides the velocity position. A plain `u8` is a Dyn Comp setting `0..=3`
/// with no harpsichord shift, so it can be passed where an `XLaw` is taken.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XLaw {
    /// Dyn Comp setting `0..=3` (`velocity_curve::DYN_COMP_PAIRS`).
    pub dyn_comp: u8,
    /// Apply the firmware's harpsichord shift (`PianoLayer::firmware_harpsichord_touch`).
    pub harpsichord_shift: bool,
    /// Position word of the timbre mode (`piano/soft_stroke.rs`): it raises the position the
    /// strokes are picked with, not `X`. 0: none.
    pub position_word: u8,
    /// Attenuation of the released note in whole dB, from its level meter (`key_up.rs`); read at
    /// note-off only. 0 is taken as 1.
    pub meter_db: u8,
}

impl From<u8> for XLaw {
    fn from(dyn_comp: u8) -> Self {
        Self {
            dyn_comp,
            harpsichord_shift: false,
            position_word: 0,
            meter_db: 0,
        }
    }
}

impl XLaw {
    /// `X` of velocity position `t` for a sound of `class`.
    ///
    /// VERIFIED: the stroke selector computes `X >> 2` when `P[0x44] != 0` (ARM `0xC00A2A74..98`,
    /// OS v1.66), and that byte reads 1 for the harpsichords and 0 for classes 4, 5, 15 and 16
    /// (ARM run). `X >> 2` equals the harpsichord word at 14 of 14 velocities 1..118
    /// (`docs/research/piano-sound-level.md` s3); test `harpsichord_words_equal_the_arm`.
    /// VERIFIED: the loader stores `class == 7` in that byte (`0xC00A3EE4..0xC00A3EFC`,
    /// `docs/research/piano-harpsichord.md` s1).
    pub(super) fn x(self, class: u8, t: u8) -> i16 {
        let x = x_from_position_dyn(t, self.dyn_comp);
        if self.harpsichord_shift && class == CLASS_HARPSICHORD {
            x >> 2
        } else {
            x
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::touch_curve::TouchCurve;
    use super::super::super::velocity_level::amplitude_q23;
    use super::super::{test_image, NpnoLevel, CLASS_BYTE};
    use super::*;
    use crate::cbin::Ns4BackupArchive;

    const SHIFT: XLaw = XLaw {
        dyn_comp: 0,
        harpsichord_shift: true,
        position_word: 0,
        meter_db: 0,
    };

    #[test]
    fn only_the_harpsichord_class_shifts_and_only_when_asked() {
        // Velocity 1 is position 200: X = (109 * 200) >> 7 = 170, shifted 42.
        assert_eq!(XLaw::from(0).x(CLASS_HARPSICHORD, 200), 170);
        assert_eq!(SHIFT.x(CLASS_HARPSICHORD, 200), 42);
        assert_eq!(SHIFT.x(4, 200), 170);
        assert_eq!(XLaw::from(2).dyn_comp, 2);
    }

    #[test]
    fn a_class_seven_voice_takes_the_shifted_x() {
        let mut image = test_image(60, &[(0, 50, 0)], -20);
        image[CLASS_BYTE] = CLASS_HARPSICHORD;
        let model = NpnoLevel::parse(&image).unwrap();
        let t = TouchCurve::Medium.velocity_position(30);
        let voices = model.voices_dyn(60, 30, TouchCurve::Medium, true, SHIFT);
        let x = XLaw::from(0).x(CLASS_HARPSICHORD, t);
        assert_eq!(voices.len(), 1);
        assert_eq!(voices[0].amplitude_q23, amplitude_q23(50, x >> 2, -20));
        let plain = model.voices_dyn(60, 30, TouchCurve::Medium, true, 0);
        assert_eq!(plain[0].amplitude_q23, amplitude_q23(50, x, -20));
    }

    /// Factory bank words the ARM wrote to DM `0x9252A` (boot program, Touch Medium); returns
    /// early without `.reference/` or `NS4_FACTORY_BACKUP` (D20).
    #[test]
    fn harpsichord_words_equal_the_arm() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        let archive = Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        type Words = [(u8, u8, u32); 4];
        let cases: [(&str, Words); 2] = [
            (
                "Piano/Clavinet/French Harpsi 1D  6.1.npno",
                [
                    (60, 100, 500_612),
                    (60, 40, 315_365),
                    (48, 100, 767_602),
                    (72, 127, 989_724),
                ],
            ),
            (
                "Piano/Clavinet/Ital Harpsich 1B Long  6.1.npno",
                [
                    (60, 100, 785_544),
                    (60, 40, 494_862),
                    (48, 100, 716_198),
                    (72, 127, 1_073_085),
                ],
            ),
        ];
        for (name, words) in cases {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            let model = NpnoLevel::parse(&bytes).unwrap();
            for (note, velocity, want) in words {
                let voices = model.voices_dyn(note, velocity, TouchCurve::Medium, true, SHIFT);
                assert_eq!(voices[0].amplitude_q23, want, "{name} {note} {velocity}");
            }
        }
    }

    /// VERIFIED: the level words of ARM note-on runs under Dyn Comp Off, 1, 2 and 3
    /// (`tools/arm_piano_dyn_comp_levels.py`): a grand, an upright, a Wurlitzer, a Clavinet and a
    /// harpsichord. Returns early without the factory backup (D20).
    #[test]
    fn dyn_comp_levels_equal_the_arm() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        type Rows = [[&'static [i64]; 4]; 5];
        let cases: [(&str, u8, Rows); 5] = [
            (
                "Piano/Grand/Velvet Grand Med 6.1.npno",
                60,
                [
                    [
                        &[208_063, 191_900],
                        &[370_727, 341_928],
                        &[660_561, 609_246],
                        &[1_150_104, 1_060_759],
                    ], // velocity 1
                    [
                        &[1_048_576, 967_118],
                        &[1_415_944, 1_305_948],
                        &[1_868_350, 1_723_209],
                        &[2_522_926, 2_326_936],
                    ], // velocity 40
                    [
                        &[1_890_059, 1_890_059],
                        &[2_221_855, 2_221_855],
                        &[2_552_241, 2_552_241],
                        &[3_000_282, 3_000_282],
                    ], // velocity 64
                    [
                        &[3_780_118, 3_736_700],
                        &[3_693_780, 3_651_353],
                        &[3_609_414, 3_567_956],
                        &[3_526_975, 3_486_464],
                    ], // velocity 100
                    [
                        &[5_729_588, 5_534_417],
                        &[5_104_483, 4_930_605],
                        &[4_547_577, 4_392_670],
                        &[4_051_430, 3_913_424],
                    ], // velocity 127
                ],
            ),
            (
                "Piano/Upright/Amber Upright XL 6.2.npno",
                48,
                [
                    [
                        &[187_517, 167_059],
                        &[334_118, 297_665],
                        &[595_331, 530_379],
                        &[1_036_532, 923_445],
                    ], // velocity 1
                    [
                        &[945_029, 841_925],
                        &[1_276_120, 1_136_894],
                        &[1_683_851, 1_500_141],
                        &[2_273_788, 2_025_715],
                    ], // velocity 40
                    [
                        &[1_645_392, 1_645_392],
                        &[1_934_237, 1_934_237],
                        &[2_221_855, 2_221_855],
                        &[2_611_897, 2_611_897],
                    ], // velocity 64
                    [
                        &[3_290_784, 3_329_021],
                        &[3_215_622, 3_252_986],
                        &[3_142_177, 3_178_688],
                        &[3_070_410, 3_106_086],
                    ], // velocity 100
                    [
                        &[4_987_896, 4_987_896],
                        &[4_443_710, 4_443_710],
                        &[3_958_896, 3_958_896],
                        &[3_526_975, 3_526_975],
                    ], // velocity 127
                ],
            ),
            (
                "Piano/Electric/Wurlitzer 1  6.3.npno",
                72,
                [
                    [
                        &[116_771, 116_771],
                        &[208_063, 208_063],
                        &[370_727, 370_727],
                        &[645_474, 645_474],
                    ], // velocity 1
                    [
                        &[588_493, 588_493],
                        &[794_672, 794_672],
                        &[1_048_576, 1_048_576],
                        &[1_415_944, 1_415_944],
                    ], // velocity 40
                    [
                        &[1_290_948, 1_163_468],
                        &[1_517_571, 1_367_712],
                        &[1_743_232, 1_571_088],
                        &[2_049_253, 1_846_890],
                    ], // velocity 64
                    [
                        &[2_931_755, 2_767_208],
                        &[2_864_794, 2_704_005],
                        &[2_799_362, 2_642_246],
                        &[2_735_424, 2_581_897],
                    ], // velocity 100
                    [
                        &[4_707_947, 4_873_972],
                        &[4_194_304, 4_342_216],
                        &[3_736_700, 3_868_474],
                        &[3_329_021, 3_446_419],
                    ], // velocity 127
                ],
            ),
            (
                "Piano/Clavinet/Clavinet D6  6.1.npno",
                60,
                [
                    [&[86_475], &[154_081], &[274_541], &[478_005]], // velocity 1
                    [&[435_808], &[588_493], &[776_521], &[1_048_576]], // velocity 40
                    [&[956_010], &[1_123_836], &[1_290_948], &[1_517_571]], // velocity 64
                    [&[2_097_152], &[2_049_253], &[2_002_448], &[1_956_712]], // velocity 100
                    [&[3_106_086], &[2_767_208], &[2_465_302], &[2_196_335]], // velocity 127
                ],
            ),
            (
                "Piano/Clavinet/French Harpsi 1D  6.1.npno",
                60,
                [
                    [&[212_927], &[244_589], &[280_959], &[322_737]], // velocity 1
                    [&[315_365], &[345_901], &[370_727], &[397_336]], // velocity 40
                    [&[388_260], &[406_623], &[416_127], &[435_808]], // velocity 64
                    [&[500_612], &[500_612], &[489_178], &[489_178]], // velocity 100
                    [&[561_918], &[549_083], &[536_542], &[524_288]], // velocity 127
                ],
            ),
        ];
        let archive = Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        for (name, note, rows) in cases {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            let model = NpnoLevel::parse(&bytes).unwrap();
            for (velocity, row) in [1u8, 40, 64, 100, 127].into_iter().zip(rows) {
                for (dyn_comp, want) in (0u8..).zip(row) {
                    let law = XLaw {
                        dyn_comp,
                        harpsichord_shift: model.is_harpsichord(),
                        position_word: 0,
                        meter_db: 0,
                    };
                    let got: Vec<i64> = model
                        .voices_dyn(note, velocity, TouchCurve::Medium, true, law)
                        .iter()
                        .map(|v| i64::from(v.amplitude_q23))
                        .collect();
                    assert!(
                        got.len() == want.len()
                            && got.iter().zip(want).all(|(a, b)| (a - b).abs() <= 2),
                        "{name} velocity {velocity} dyn comp {dyn_comp}: {got:?} != {want:?}"
                    );
                }
            }
        }
    }
}
