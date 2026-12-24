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
}

impl From<u8> for XLaw {
    fn from(dyn_comp: u8) -> Self {
        Self {
            dyn_comp,
            harpsichord_shift: false,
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
    /// ASSUMED: the loader sets the byte from the class byte 7 (the only class seen with it).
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
}
