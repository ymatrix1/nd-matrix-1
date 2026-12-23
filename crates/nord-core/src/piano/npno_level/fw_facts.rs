//! Per-sound data behind Dyn Comp and Soft Release, read from the `.npno` file for the opt-ins
//! `PianoLayer::firmware_dyn_comp_law` and `PianoLayer::firmware_soft_release`.
//!
//! EMPIRICAL: ARM runs of OS v1.66 over the 38 factory files with one-off scripts that are not
//! committed (D1293, `docs/research/piano-dyncomp-soft-release.md`). Offsets are file offsets. The
//! version compare is read from the listing, and which of the file's copies of the word the loader
//! reads is not traced (this module reads the one at `0x648`).

use super::{be16, NpnoLevel, COUNTS};

/// Library version word. The firmware applies Dyn Comp only to version 6 (`0x464`).
/// EMPIRICAL: compare read from the listing and one forced version 5 run, not committed
/// (`piano-dyncomp-soft-release.md` s2).
const VERSION_V6: u16 = 0x0464;
/// Harpsichord class (file byte `0x44`): no Dyn Comp.
/// EMPIRICAL: forced French Harpsichord run, not committed (same s2).
const CLASS_HARPSICHORD: u8 = 7;
/// `1` when the sound has Soft Release data.
/// EMPIRICAL: ARM runs over the 38 files, not committed (same s3).
const SOFT_FLAG: usize = 0x43C;
/// Release type: 0 exponential, 1 timed ramp, 2 shaped (electric pianos, Wurlitzers, Clavinet).
/// EMPIRICAL: same source (s3).
const RELEASE_TYPE: usize = 0x4C8;
/// Per-key release code, used as the normal code by classes without a per-stroke one.
/// EMPIRICAL: same source (s3). That the key is the sounding one (octave shift included) is
/// ASSUMED.
const KEY_RELEASE_CODE: usize = 0x238;
/// Per-key signed byte of the key-up level with Soft Release on (the normal table is `0x2B8`).
/// EMPIRICAL: same source (s3, 144 of 144 words).
const B_KEY_UP_SOFT: usize = 0x5CE;
/// Non-zero when the sound takes String Res resonance: the ARM skips that job on zero.
/// VERIFIED: listing `0xC00BD7D0..0xC00BD7E8` and `0xC00AF100` (the job runs with the layer's
/// String Res on and this byte, at `sound + 0x641C`, non-zero), D1373. EMPIRICAL: that the byte
/// sits there and leaves the note-on levels alone is a one-off patched-byte run, not committed.
const STRING_RES_FLAG: usize = 0x54B;
/// Classes whose normal release code is the stroke record byte `+0x72`.
/// EMPIRICAL: same source (s3).
const RECORD_CODE_CLASSES: [u8; 5] = [1, 2, 3, 5, 6];
/// Time constant of release code [`REF_CODE`]; six codes double it. EMPIRICAL: fit of the firmware
/// table (one-off script, not committed), within 1.1 % for codes 20..=70.
const REF_TAU_S: f32 = 0.044;
/// EMPIRICAL: the code of [`REF_TAU_S`], same fit.
const REF_CODE: f32 = 46.0;

/// Data of one file that only the two opt-ins read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FwFacts {
    version: u16,
    soft_data: bool,
    string_res: bool,
    release_type: u8,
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
            string_res: *bytes.get(STRING_RES_FLAG)? != 0,
            key_codes,
            key_up_soft,
        })
    }
}

fn tau_of_code(code: u8) -> f32 {
    REF_TAU_S * ((f32::from(code) - REF_CODE) / 6.0).exp2()
}

impl NpnoLevel {
    /// The firmware applies Dyn Comp to version 6 libraries other than harpsichords.
    pub fn dyn_comp_eligible(&self) -> bool {
        self.facts.version == VERSION_V6 && self.class != CLASS_HARPSICHORD
    }

    /// The file carries Soft Release data.
    pub fn has_soft_release(&self) -> bool {
        self.facts.soft_data
    }

    /// The firmware runs its String Res job for this sound (file byte `0x54B`).
    pub fn has_string_res(&self) -> bool {
        self.facts.string_res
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
        assert!(!model(0x0464, 0, 0, [46, 46], 7).dyn_comp_eligible());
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
}
