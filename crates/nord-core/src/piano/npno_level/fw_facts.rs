//! Per-sound data behind Dyn Comp and Soft Release, read from the `.npno` file for the opt-ins
//! `PianoLayer::firmware_dyn_comp_law` and `PianoLayer::firmware_soft_release`.
//!
//! Offsets are file offsets. Header values across the 38 factory `.npno` files, the release-time
//! law error, and the ARM String Res gate sites are checked by `tools/check_npno_fw_facts.py`.
//! Which of the file's three copies of the version word the loader reads, the version-5 gate
//! (one-off run), and the 144-of-144 Soft Release key-up formula remain EMPIRICAL
//! (D1293, `docs/research/piano-dyncomp-soft-release.md`).

use super::{be16, NpnoLevel, COUNTS};

/// Library version word. The firmware applies Dyn Comp only to version 6 (`0x464`).
/// VERIFIED (`tools/check_npno_fw_facts.py`): all 38 factory files carry `0x0464` at `0x30`,
/// `0x42`, and `0x648` (`COUNTS`). EMPIRICAL: which copy the loader reads and the version-5 gate
/// compare (listing and one forced version 5 run, `piano-dyncomp-soft-release.md` s2).
const VERSION_V6: u16 = 0x0464;
/// Harpsichord class (file byte `0x44`).
/// VERIFIED (`tools/check_npno_fw_facts.py`, `tools/arm_piano_dyn_comp_levels.py`): class 7
/// matches the 3 factory harpsichords; Dyn Comp applies together with the `X >> 2` shift (12 of
/// 12 on French Harpsi, `piano-dyncomp-soft-release.md` s6; s2 earlier read the gate as off).
pub(super) const CLASS_HARPSICHORD: u8 = 7;
/// `1` when the sound has Soft Release data.
/// VERIFIED (`tools/check_npno_fw_facts.py`): every factory file holds `0` or `1` (31 with `1`,
/// 7 with `0`; `piano-dyncomp-soft-release.md` s3).
const SOFT_FLAG: usize = 0x43C;
/// Release type: 0 exponential, 1 timed ramp, 2 shaped (electric pianos, Wurlitzers, Clavinet).
/// VERIFIED (`tools/check_npno_fw_facts.py`): every factory file holds `0`, `1`, or `2`
/// (21 exponential, 5 timed ramp, 12 shaped).
const RELEASE_TYPE: usize = 0x4C8;
/// Per-key release code, used as the normal code by classes without a per-stroke one.
/// VERIFIED (`tools/check_npno_fw_facts.py`): all 128 bytes across the 38 factory files lie in
/// `13..=57`. That the key is the sounding one (octave shift included) is ASSUMED.
const KEY_RELEASE_CODE: usize = 0x238;
/// Per-key signed byte of the key-up level with Soft Release on (the normal table is `0x2B8`).
/// VERIFIED (`tools/check_npno_fw_facts.py`): notes `0..=121` fit before `COUNTS` (`0x648`),
/// covering every mapped factory key (max MIDI note `108`). Note: parsing 128 bytes overlaps
/// `COUNTS` (`0x648..0x64E`) for MIDI notes `122..=127` (not mapped in any factory file).
/// EMPIRICAL: 144 of 144 key-up level words (`piano-dyncomp-soft-release.md` s3).
const B_KEY_UP_SOFT: usize = 0x5CE;
/// Non-zero when the sound takes String Res resonance: the ARM skips that job on zero.
/// VERIFIED (`tools/check_npno_fw_facts.py`, `tools/arm_piano_string_res_voices.py`): listing
/// `0xC00BD7D0..0xC00BD7E8` and `0xC00AF100` gate on `sound + 0x641C` (D1373), and 21 of 38
/// factory files hold `0` (17 non-zero). EMPIRICAL: that the byte leaves note-on levels alone
/// is a one-off patched-byte run, not committed.
/// Checked by `tests::string_res_off_matches_the_firmware_levels`.
const STRING_RES_FLAG: usize = 0x54B;
/// The same byte in the loaded sound object, as the ARM addresses it.
#[cfg(test)]
const STRING_RES_SOUND_OFFSET: u32 = 0x641C;
/// The first key of the sound without a damper, and with it the end of the String Res voices.
/// VERIFIED (`tools/arm_piano_resonance_voices.py`): the byte is the ARM's upper key plus one on
/// ten factory grands and uprights (`docs/research/piano-resonance-voices.md` s3).
pub(super) const FIRST_UNDAMPED_KEY: usize = 0x439;
/// Signed dB of the sound's String Res voices of the struck key (grands 0, uprights -6 or -2).
/// VERIFIED: same source, the ARM gain words of the same ten files.
/// Checked by `tools/arm_piano_resonance_voices.py`, `tests::velvet_grand_levels_equal_the_arm`.
pub(super) const RES_LEVEL_DB: usize = 0x5CD;
/// The row of the sound's section 0 filter (`piano/deemphasis.rs`): 0 none, 1 or 2.
/// VERIFIED (`tools/arm_piano_deemphasis.py`): the byte equals the word the ARM holds after the
/// select on all 38 factory files, and follows a patched byte.
const DEEMPHASIS_ROW: usize = 0xB5;
/// Classes whose normal release code is the stroke record byte `+0x72`.
/// EMPIRICAL: same source (s3).
const RECORD_CODE_CLASSES: [u8; 5] = [1, 2, 3, 5, 6];
/// Time constant of release code [`REF_CODE`]; six codes double it.
/// VERIFIED (`tools/check_npno_fw_facts.py`, `tools/arm_piano_release_time.py`): matches 14 ARM
/// `F16` release words with max error `2.214%` at code `83` (`1.397%` over factory codes `13..=77`,
/// `0.041%` at code `46`, `0.000%` at code `100`).
const REF_TAU_S: f32 = 0.044;
/// The reference code of [`REF_TAU_S`], same check (`tools/check_npno_fw_facts.py`).
const REF_CODE: f32 = 46.0;

/// Data of one file that only the two opt-ins read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FwFacts {
    version: u16,
    soft_data: bool,
    string_res: bool,
    first_undamped: u8,
    res_level_db: i8,
    release_type: u8,
    deemphasis: u8,
    key_codes: [u8; 128],
    pub(super) key_up_soft: [i8; 128],
}

impl FwFacts {
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        let mut key_codes = [0u8; 128];
        key_codes.copy_from_slice(bytes.get(KEY_RELEASE_CODE..KEY_RELEASE_CODE + 128)?);
        let mut key_up_soft = [0i8; 128];
        for (note, b) in key_up_soft.iter_mut().enumerate() {
            *b = *bytes.get(B_KEY_UP_SOFT + note)? as i8;
        }
        Some(Self {
            version: be16(bytes, COUNTS)?,
            soft_data: *bytes.get(SOFT_FLAG)? == 1,
            release_type: *bytes.get(RELEASE_TYPE)?,
            deemphasis: *bytes.get(DEEMPHASIS_ROW)?,
            string_res: *bytes.get(STRING_RES_FLAG)? != 0,
            first_undamped: *bytes.get(FIRST_UNDAMPED_KEY)?,
            res_level_db: *bytes.get(RES_LEVEL_DB)? as i8,
            key_codes,
            key_up_soft,
        })
    }
}

/// VERIFIED (`tools/arm_piano_release_time.py`): the longest release the ARM writes for a stroke
/// record code, reached by code 100 (`F16` 0.9999979). Factory codes end at 77.
const MAX_TAU_S: f32 = 21.475;

fn tau_of_code(code: u8) -> f32 {
    (REF_TAU_S * ((f32::from(code) - REF_CODE) / 6.0).exp2()).min(MAX_TAU_S)
}

impl NpnoLevel {
    /// The firmware applies Dyn Comp to version 6 libraries.
    ///
    /// VERIFIED: ARM level words of grand, upright, electric, Clavinet and harpsichord sounds
    /// (`docs/research/piano-dyncomp-soft-release.md` s6). The version gate is EMPIRICAL (all
    /// factory files are version 6).
    /// Checked by `tests::dyn_comp_levels_equal_the_arm`.
    pub fn dyn_comp_eligible(&self) -> bool {
        self.facts.version == VERSION_V6
    }

    /// `true` for a harpsichord (class 7), whose words also take the `X >> 2` shift.
    pub(crate) fn is_harpsichord(&self) -> bool {
        self.class == CLASS_HARPSICHORD
    }

    /// The file carries Soft Release data.
    pub fn has_soft_release(&self) -> bool {
        self.facts.soft_data
    }

    /// The firmware runs its String Res job for this sound (file byte `0x54B`).
    pub fn has_string_res(&self) -> bool {
        self.facts.string_res
    }

    /// The first key without a damper (file byte `0x439`).
    pub(crate) fn first_undamped_key(&self) -> u8 {
        self.facts.first_undamped
    }

    /// Level of the struck key's String Res voices in dB (file byte `0x5CD`).
    pub(crate) fn res_level_db(&self) -> i8 {
        self.facts.res_level_db
    }

    /// Release time constant of `note` on stroke `record` with Soft Release on, or `None` when
    /// Soft Release leaves the release time alone (no data, or a shaped release).
    ///
    /// Exponential sounds: `normal_tau * 2^((soft - normal) / 6)` (the firmware's ratio on the
    /// caller's base time, which is the engine's, ASSUMED). Timed-ramp sounds become exponential
    /// with the soft code's own time.
    pub fn soft_release_tau_s(&self, record: usize, note: u8, normal_tau: f32) -> Option<f32> {
        if !self.facts.soft_data {
            return None;
        }
        let stroke = self
            .roots
            .iter()
            .flat_map(|(_, strokes)| strokes)
            .find(|s| usize::from(s.index) == record)?;
        let [normal, soft] = stroke.release_codes;
        match self.facts.release_type {
            0 => {
                let normal = if RECORD_CODE_CLASSES.contains(&self.class) {
                    normal
                } else {
                    self.facts.key_codes[usize::from(note.min(127))]
                };
                Some(normal_tau * (tau_of_code(soft) / tau_of_code(normal)))
            }
            1 => Some(tau_of_code(soft)),
            _ => None,
        }
    }

    /// The sound's own release time of `note` on stroke `record` (D1408), `soft` with Soft
    /// Release: `None` for a shaped release, for the timed ramp without Soft Release (its
    /// mechanism is not known) and for an unknown record.
    ///
    /// VERIFIED (`tools/arm_piano_release_time.py`): the law of the code against ARM `F16` words
    /// of the plain key release with the codes patched, within 2.2 % at codes 13..=83 (under
    /// 0.5 % at 41..=58), which field is read included (`piano-release-time.md`).
    pub fn release_tau_s(&self, record: usize, note: u8, soft: bool) -> Option<f32> {
        let stroke = self
            .roots
            .iter()
            .flat_map(|(_, strokes)| strokes)
            .find(|s| usize::from(s.index) == record)?;
        let [normal, soft_code] = stroke.release_codes;
        let soft = soft && self.facts.soft_data;
        match (self.facts.release_type, soft) {
            (0, true) => Some(tau_of_code(soft_code)),
            (0, false) if RECORD_CODE_CLASSES.contains(&self.class) => Some(tau_of_code(normal)),
            (0, false) => Some(tau_of_code(
                self.facts.key_codes[usize::from(note.min(127))],
            )),
            (1, true) => Some(tau_of_code(soft_code)),
            _ => None,
        }
    }

    /// The per-key release code of `note` (file byte `0x238 + note`).
    pub(crate) fn key_release_code(&self, note: u8) -> u8 {
        self.facts.key_codes[usize::from(note.min(127))]
    }

    /// Time constant of a release code, the law of [`Self::release_tau_s`].
    pub(crate) fn tau_s_of_code(&self, code: u8) -> f32 {
        tau_of_code(code)
    }

    /// Whether a note of this sound starts a second, added voice.
    pub(crate) fn has_added_voice(&self) -> bool {
        super::TWO_VOICE_CLASSES.contains(&self.class)
    }

    /// The time of the linear fall of a timed-ramp release (type 1) of `note`, from the per-key
    /// code; `None` for the other release types. With Soft Release such a sound turns
    /// exponential ([`Self::release_tau_s`]), which the caller asks first.
    pub fn ramp_release_s(&self, note: u8) -> Option<f32> {
        (self.facts.release_type == 1).then(|| {
            super::super::ramp_release::ramp_seconds(
                self.facts.key_codes[usize::from(note.min(127))],
            )
        })
    }

    /// The per-key release code of `note` on a shaped-release sound (`piano/shaped_release.rs`),
    /// `None` on the other types. VERIFIED (`tools/arm_piano_shaped_release.py`): the ARM reads
    /// the per-key table for every class, also those whose exponential release reads the stroke
    /// record.
    pub(crate) fn shaped_release_code(&self, note: u8) -> Option<u8> {
        self.release_is_shaped()
            .then(|| self.facts.key_codes[usize::from(note.min(127))])
    }

    /// The row of the sound's section 0 filter.
    pub(crate) fn deemphasis_row(&self) -> u8 {
        self.facts.deemphasis
    }

    /// Release type 2: Soft Release does not change the release time.
    pub fn release_is_shaped(&self) -> bool {
        self.facts.release_type == 2
    }
}

#[cfg(test)]
/// Sets the fields of a [`super::test_image`] that this module reads.
pub(crate) fn set_facts(image: &mut [u8], version: u16, soft_flag: u8, release_type: u8) {
    image[COUNTS..COUNTS + 2].copy_from_slice(&version.to_be_bytes());
    image[SOFT_FLAG] = soft_flag;
    image[RELEASE_TYPE] = release_type;
}

#[cfg(any(test, feature = "test-support"))]
/// Sets the String Res bytes of a [`super::test_image`] and maps every key to its root 60.
pub(crate) fn set_res_facts(image: &mut [u8], first_undamped: u8, level_db: i8) {
    image[super::KEYMAP..super::KEYMAP + 128].fill(60);
    image[STRING_RES_FLAG] = 1;
    image[FIRST_UNDAMPED_KEY] = first_undamped;
    image[RES_LEVEL_DB] = level_db as u8;
}

#[cfg(test)]
mod tests {
    use super::super::{test_image, RECORDS};
    use super::*;

    fn model(version: u16, flag: u8, kind: u8, codes: [u8; 2], class: u8) -> NpnoLevel {
        let mut image = test_image(60, &[(0, 0, 0)], 0);
        set_facts(&mut image, version, flag, kind);
        image[RECORDS + 0x72..RECORDS + 0x74].copy_from_slice(&codes);
        image[super::super::CLASS_BYTE] = class;
        NpnoLevel::parse(&image).unwrap()
    }

    #[test]
    fn dyn_comp_needs_version_six_and_not_a_harpsichord() {
        assert!(model(0x0464, 0, 0, [46, 46], 5).dyn_comp_eligible());
        assert!(
            model(0x0464, 0, 0, [46, 46], 4).dyn_comp_eligible(),
            "clavinet"
        );
        assert!(!model(0x0450, 0, 0, [46, 46], 5).dyn_comp_eligible(), "v5");
        assert!(model(0x0464, 0, 0, [46, 46], 7).dyn_comp_eligible());
        assert!(model(0x0464, 0, 0, [46, 46], 7).is_harpsichord());
    }

    #[test]
    fn string_res_follows_its_file_byte() {
        let mut image = test_image(60, &[(0, 0, 0)], 0);
        assert!(!NpnoLevel::parse(&image).unwrap().has_string_res());
        image[STRING_RES_FLAG] = 1;
        assert!(NpnoLevel::parse(&image).unwrap().has_string_res());
    }

    #[test]
    fn soft_release_time_follows_the_release_type() {
        // Velvet Grand note 60: codes 46 / 52 give 44 / 88 ms, so the time doubles.
        let exp = model(0x0464, 1, 0, [46, 52], 5);
        assert!((exp.soft_release_tau_s(0, 60, 0.080).unwrap() - 0.160).abs() < 1e-6);
        let ramp = model(0x0464, 1, 1, [46, 52], 14);
        assert!((ramp.soft_release_tau_s(0, 60, 0.080).unwrap() - 0.088).abs() < 1e-6);
        let shaped = model(0x0464, 1, 2, [46, 52], 2);
        assert_eq!(shaped.soft_release_tau_s(0, 60, 0.080), None);
        assert!(shaped.release_is_shaped() && shaped.has_soft_release());
        let bare = model(0x0464, 0, 0, [46, 52], 5);
        assert_eq!(bare.soft_release_tau_s(0, 60, 0.080), None);
        assert_eq!(exp.soft_release_tau_s(9, 60, 0.080), None, "unknown record");
    }

    #[test]
    fn a_key_table_class_takes_the_code_of_the_sounding_key() {
        let mut image = test_image(60, &[(0, 0, 0)], 0);
        set_facts(&mut image, 0x0464, 0, 0);
        image[RECORDS + 0x72..RECORDS + 0x74].copy_from_slice(&[52, 52]);
        image[KEY_RELEASE_CODE + 60] = 46;
        image[KEY_RELEASE_CODE + 72] = 58;
        image[KEY_RELEASE_CODE + 84] = 255;
        image[super::super::CLASS_BYTE] = 15;
        let model = NpnoLevel::parse(&image).unwrap();
        let tau = |note| model.release_tau_s(0, note, false).unwrap();
        assert!((tau(60) - 0.044).abs() < 1e-6);
        assert!((tau(72) - 0.176).abs() < 1e-6);
        assert_eq!(tau(84), MAX_TAU_S, "clamped");
    }

    #[test]
    fn the_release_time_is_the_code_of_the_sound() {
        // Codes 46 / 52: 44 and 88 ms.
        let near = |got: Option<f32>, want: f32| (got.unwrap() - want).abs() < 1e-6;
        let exp = model(0x0464, 1, 0, [46, 52], 5);
        assert!(near(exp.release_tau_s(0, 60, false), 0.044));
        assert!(near(exp.release_tau_s(0, 60, true), 0.088));
        let bare = model(0x0464, 0, 0, [46, 52], 5);
        assert!(near(bare.release_tau_s(0, 60, true), 0.044), "no soft data");
        let ramp = model(0x0464, 1, 1, [46, 52], 14);
        assert_eq!(ramp.release_tau_s(0, 60, false), None);
        assert!(near(ramp.release_tau_s(0, 60, true), 0.088));
        assert_eq!(
            model(0x0464, 1, 2, [46, 52], 2).release_tau_s(0, 60, false),
            None
        );
        assert_eq!(exp.release_tau_s(9, 60, false), None, "unknown record");
    }

    #[test]
    fn classes_without_a_record_code_use_the_key_code() {
        let mut image = test_image(60, &[(0, 0, 0)], 0);
        set_facts(&mut image, 0x0464, 1, 0);
        image[super::super::CLASS_BYTE] = 14;
        image[KEY_RELEASE_CODE + 60] = 40;
        image[RECORDS + 0x72..RECORDS + 0x74].copy_from_slice(&[46, 46]);
        let tau = NpnoLevel::parse(&image)
            .unwrap()
            .soft_release_tau_s(0, 60, 0.080)
            .unwrap();
        assert!((tau - 0.160).abs() < 1e-6, "{tau}");
    }

    /// `F16` release times the ARM wrote with the stroke codes of Velvet Grand patched
    /// (`tools/arm_piano_release_time.py`), in ms.
    #[test]
    fn release_law_is_within_2_2_percent_of_the_arm_words() {
        for (code, arm_ms) in [
            (13, 0.9856),
            (16, 1.392),
            (30, 6.977),
            (33, 9.855),
            (46, 44.018),
            (49, 62.183),
            (55, 124.07),
            (58, 175.2),
            (70, 696.47),
            (73, 983.57),
            (77, 1558.65),
            (80, 2196.29),
            (83, 3092.4),
            (100, 21475.03),
        ] {
            let got = f64::from(tau_of_code(code)) * 1000.0;
            assert!((got / arm_ms - 1.0).abs() < 0.0222, "code {code}: {got}");
        }
    }

    /// The String Res bytes of factory sounds: flag (`0x54B`), first undamped key (`0x439`) and
    /// level (`0x5CD`), as the ARM runs of `tools/arm_piano_resonance_voices.py` behave on them
    /// (no voices on Bright Grand and EGrand, whose flag is 0). Returns early without the factory
    /// backup (D20).
    #[test]
    fn factory_string_res_bytes_equal_the_arm_behaviour() {
        let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
            return;
        };
        for (name, on, first, db) in [
            ("Grand/Velvet Grand Med 6.1", true, 89, 0),
            ("Grand/Silver Grand Med 6.1", true, 91, 0),
            ("Grand/Bright Grand Sml 6.1", false, 90, 0),
            ("Grand/EGrand 3 Sml 6.1", false, 92, -8),
            ("Upright/Felt Upright Lrg 6.2", true, 92, -2),
            ("Upright/Black Upright Med 6.1", true, 92, -6),
        ] {
            let member = format!("Piano/{name}.npno");
            let m = NpnoLevel::parse(&archive.read_entry(&mut file, &member).unwrap()).unwrap();
            assert_eq!(m.has_string_res(), on, "{name}");
            assert_eq!(m.first_undamped_key(), first, "{name}");
            assert_eq!(m.res_level_db(), db, "{name}");
        }
    }

    /// `add #0x6000`, `ldrb [r3, #0x41C]`, `cmp #0`, `beq` at ARM `0xC00BD7DC..0xC00BD7E8` and the
    /// same byte at `0xC00AF100`. Returns early without the v1.66 update file.
    #[test]
    fn the_job_is_skipped_on_a_zero_byte_in_the_image() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        let base = code.immediate(0xC00B_D7DC);
        for load in [0xC00B_D7E0, 0xC00A_F100] {
            let offset = code.instruction(load) & 0xFFF;
            assert_eq!(base + offset, STRING_RES_SOUND_OFFSET, "{load:#x}");
        }
        for (compare, branch) in [(0xC00B_D7E4, 0xC00B_D7E8), (0xC00A_F104, 0xC00A_F108)] {
            assert_eq!(code.immediate(compare), 0);
            assert_eq!(code.instruction(branch) >> 24, 0x0A, "not beq");
        }
    }
}
