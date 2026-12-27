//! Start state and sine-bank words of the Vox post stage `0x12272D`, read at setup time from the
//! user's own OS update file (D128).
//!
//! All words are loader data of the PNO image, core 1 (`bank0_CODE`, download index 1), at byte
//! `4 * address` ([`crate::dsp_image`]): no install delta and no ARM output is needed. Nothing is
//! stored. Without a file the Vox chain still runs (same weights, filters and level law), from
//! made-up start phases and with stand-in sines for the top rows.
//!
//! VERIFIED: the 169 words read from the v1.66 update file equal the former tracked
//! `vox_image.rs`, 0 differing (`the_real_update_file_holds_the_verified_words`, run it with
//! `NS4_WAVE_TABLES` set).

use crate::dsp_image::{self, cache::ImageCache, ldr};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// Number of note start phases.
pub(super) const NOTES: usize = 84;
/// Number of sine oscillators.
pub(super) const SINES: usize = 36;

/// VERIFIED: DM addresses of the post stage (`tools/organ_vox_image.py`, listing
/// `docs/research/organ-post-stage.md`). The words at them are read from the file.
///
/// LFO start phase (both lanes); no ARM message and no DSP instruction other than the per frame
/// `+= 0x905A3` writes it.
const LFO: u32 = 0xE_21F0;
/// Note phases (84); the oscillators free-run and nothing resets them at key-down.
const NOTE_PHASES: u32 = 0xE_2B14;
/// Sine start phases per octave group, at `+0`, `+24`, `+32`.
const SINE_PHASES: u32 = 0xE_2B98;
/// Sine phase steps (36).
const LADDER: u32 = 0xE_2C8E;
/// Sine gains (float words) per group, at `+0`, `+12`, `+24`, `+32`.
const GAINS: u32 = 0xE_2BBC;
/// Sine base word.
const BASE: u32 = 0xE_2BE0;
/// Sine polynomial words c7, c5, c3, c1, every second word.
const POLY: u32 = 0xE_2CB8;
/// Bucket pair table: sine `j` adds to bucket `DM(PAIRS + 2 (j >> 1)) + (j & 1)`.
const PAIRS: u32 = 0x9_5E22;
/// VERIFIED: rows 84..95 of the block, the number of buckets (`vox_sines::BUCKETS`).
/// Check: `the_real_update_file_holds_the_verified_words`.
const BUCKET_COUNT: u32 = 12;

/// The words the Vox bank starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct VoxData {
    pub(super) lfo_start: u32,
    pub(super) note_start: [u32; NOTES],
    pub(super) sine_ladder: [u32; SINES],
    pub(super) sine_start: [u32; 3],
    pub(super) sine_gain_words: [u32; 4],
    pub(super) sine_base: u32,
    pub(super) sine_poly_words: [u32; 4],
    pub(super) sine_bucket: [u8; SINES],
}

impl VoxData {
    /// The words of a flat core 1 SRAM image.
    fn from_sram(sram: &[u8]) -> Result<Self, String> {
        let word = |a: u32| ldr::dm_word(sram, a);
        let mut sine_bucket = [0u8; SINES];
        for (j, b) in sine_bucket.iter_mut().enumerate() {
            let j = j as u32;
            let v = word(PAIRS + 2 * (j >> 1)).saturating_add(j & 1);
            if v >= BUCKET_COUNT {
                return Err(format!("Vox bank: sine {j} names bucket {v}"));
            }
            *b = v as u8;
        }
        Ok(Self {
            lfo_start: word(LFO),
            note_start: std::array::from_fn(|k| word(NOTE_PHASES + k as u32)),
            sine_ladder: std::array::from_fn(|j| word(LADDER + j as u32)),
            sine_start: [0, 24, 32].map(|j| word(SINE_PHASES + j)),
            sine_gain_words: [0, 12, 24, 32].map(|j| word(GAINS + j)),
            sine_base: word(BASE),
            sine_poly_words: std::array::from_fn(|i| word(POLY + 2 * i as u32)),
            sine_bucket,
        })
    }

    /// The words of the user's OS update file `path` (`.exe`, `.dmg`, `.zip` or the container).
    fn from_file(path: &Path) -> Result<Self, String> {
        let at = |e: String| format!("{}: {e}", path.display());
        let (code, os_ver) = dsp_image::bank0_code_and_version(path)?;
        let pno = dsp_image::image_of(&code, dsp_image::PNO).map_err(at)?;
        dsp_image::check_pno_support("Vox", os_ver, pno).map_err(|e| at(e.to_string()))?;
        Self::from_sram(&ldr::core_sram(pno, 0).map_err(at)?).map_err(at)
    }

    /// Made-up words for tests that only need a running bank (no firmware values).
    #[cfg(test)]
    pub(super) fn synthetic() -> Self {
        Self {
            lfo_start: 0x8000_0000,
            note_start: std::array::from_fn(|k| 0x0123_4567u32.wrapping_mul(k as u32 + 1)),
            sine_ladder: std::array::from_fn(|j| 0x1000_0000 + 0x0100_0000 * j as u32),
            sine_start: [0x1000_0000, 0x2000_0000, 0x3000_0000],
            sine_gain_words: [1.0f32, 0.5, 0.25, 0.125].map(f32::to_bits),
            sine_base: 0x4000_0000,
            sine_poly_words: [0.0f32, 0.0, -0.5, 1.5].map(f32::to_bits),
            sine_bucket: std::array::from_fn(|j| (j % 12) as u8),
        }
    }
}

static CACHE: ImageCache<VoxData> = ImageCache::new();
static INSTALLED: OnceLock<Arc<VoxData>> = OnceLock::new();

/// Reads the Vox words of the update file at `path` and keeps them for the organ layers built
/// afterwards, for hosts that cannot set `NS4_WAVE_TABLES` (the plugin). The variable still wins;
/// the first installed file stays. Setup time only: reads the file.
pub fn install_from(path: &Path) -> Result<(), String> {
    if INSTALLED.get().is_none() {
        let data = Arc::new(VoxData::from_file(path)?);
        let _ = INSTALLED.set(data);
    }
    Ok(())
}

/// The words for a new layer: of the file named by `NS4_WAVE_TABLES`, else the installed ones.
/// `Ok(None)` without either. Read once per path and kept (setup time only).
pub(super) fn current() -> Result<Option<Arc<VoxData>>, String> {
    from_setting(std::env::var(WAVE_TABLES_ENV).ok().as_deref())
}

fn from_setting(value: Option<&str>) -> Result<Option<Arc<VoxData>>, String> {
    let named = CACHE.get(value, VoxData::from_file)?;
    Ok(named.or_else(|| INSTALLED.get().cloned()))
}

/// [`current`] for a new organ layer: a file that cannot be used is reported once and leaves the
/// stand-ins.
pub(super) fn current_or_report() -> Option<Arc<VoxData>> {
    static REPORTED: std::sync::Once = std::sync::Once::new();
    current().unwrap_or_else(|e| {
        REPORTED.call_once(|| eprintln!("ns4: Vox plays without the OS update file ({e})"));
        None
    })
}

/// Whether the image words are there: `Ok(false)` without an update file (stand-in start phases,
/// stand-in sines), `Err` with the reason when a named file cannot be used.
pub fn firmware_status() -> Result<bool, String> {
    current().map(|d| d.is_some())
}

/// The words of the user's file, or `None` with a note (tests that compare against the firmware
/// skip by absence, never `#[ignore]`).
#[cfg(test)]
#[track_caller]
pub(super) fn real_data() -> Option<Arc<VoxData>> {
    let data = current().unwrap();
    if data.is_none() {
        nord_testskip::skip(format_args!(
            "{WAVE_TABLES_ENV} unset: needs the OS update file"
        ));
    }
    data
}

/// PNO core 1 SRAM of the OS update file `NS4_WAVE_TABLES` names, for tests that compare
/// constants with the image; `None` (with a note) when it is unset.
#[cfg(test)]
#[track_caller]
pub(super) fn image_pno_sram() -> Option<Vec<u8>> {
    let Ok(path) = std::env::var(WAVE_TABLES_ENV) else {
        nord_testskip::skip(format_args!(
            "{WAVE_TABLES_ENV} unset: skipping a test that needs the OS update file"
        ));
        return None;
    };
    let (code, _) = dsp_image::bank0_code_and_version(path.as_ref()).unwrap();
    let pno = dsp_image::image_of(&code, dsp_image::PNO).unwrap();
    Some(ldr::core_sram(pno, 0).unwrap())
}

/// `true` when `word` is a 32 bit immediate (high parcel, then low) somewhere in the short word
/// address range `routine` of the image.
#[cfg(test)]
pub(super) fn immediate_in(sram: &[u8], routine: std::ops::Range<usize>, word: u32) -> bool {
    let parcel = |a: usize| u16::from_le_bytes([sram[2 * a], sram[2 * a + 1]]);
    routine
        .into_iter()
        .any(|a| u32::from(parcel(a)) << 16 | u32::from(parcel(a + 1)) == word)
}

/// The unpacked v1.66 ARM `bank0_CODE` (`NS4_ARM_CODE_166`, else `target/fw_unpacked`), for
/// tests that read tables at their v1.66 offsets; `None` (with a note) when it is absent.
#[cfg(test)]
#[track_caller]
pub(super) fn arm_code_v166() -> Option<Vec<u8>> {
    let path = std::env::var("NS4_ARM_CODE_166").unwrap_or_else(|_| {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/fw_unpacked/bank0_CODE.bin"
        )
        .into()
    });
    let code = std::fs::read(path).ok();
    if code.is_none() {
        nord_testskip::skip("no v1.66 bank0_CODE: skipping a test that needs it");
    }
    code
}

/// The little-endian word at byte `at` of an image.
#[cfg(test)]
pub(super) fn code_word(code: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(code[at..at + 4].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_sram() -> Vec<u8> {
        let mut sram = vec![0u8; ldr::SRAM_BYTES];
        let mut put = |a: u32, w: u32| {
            sram[4 * a as usize..4 * a as usize + 4].copy_from_slice(&w.to_le_bytes());
        };
        put(LFO, 0x8000_0000);
        for k in 0..NOTES as u32 {
            put(NOTE_PHASES + k, 100 + k);
        }
        for j in 0..SINES as u32 {
            put(LADDER + j, 200 + j);
            put(SINE_PHASES + j, 300 + j);
            put(GAINS + j, 400 + j);
        }
        put(BASE, 7);
        for i in 0..8 {
            put(POLY + i, 500 + i);
        }
        for q in 0..18 {
            put(PAIRS + 2 * q, 2 * (q % 6));
        }
        sram
    }

    #[test]
    fn every_word_comes_from_its_address() {
        let d = VoxData::from_sram(&synthetic_sram()).unwrap();
        assert_eq!(d.lfo_start, 0x8000_0000);
        assert_eq!((d.note_start[0], d.note_start[83]), (100, 183));
        assert_eq!((d.sine_ladder[0], d.sine_ladder[35]), (200, 235));
        assert_eq!(d.sine_start, [300, 324, 332]);
        assert_eq!(d.sine_gain_words, [400, 412, 424, 432]);
        assert_eq!(d.sine_base, 7);
        assert_eq!(d.sine_poly_words, [500, 502, 504, 506]);
        assert_eq!(&d.sine_bucket[..4], &[0, 1, 2, 3]);
        assert_eq!(d.sine_bucket[12], 0);
    }

    #[test]
    fn a_bucket_outside_the_block_is_an_error() {
        let mut sram = synthetic_sram();
        sram[4 * PAIRS as usize] = 12;
        let e = VoxData::from_sram(&sram).unwrap_err();
        assert!(e.contains("bucket 12"), "{e}");
    }

    #[test]
    fn a_missing_file_is_reported_and_no_file_is_not_an_error() {
        let e = VoxData::from_file(Path::new("no/such/vox.exe")).unwrap_err();
        assert!(e.contains("no/such/vox.exe"), "{e}");
        assert!(from_setting(Some("no/such/vox.exe")).is_err());
        assert!(install_from(Path::new("no/such/vox.exe")).is_err() || INSTALLED.get().is_some());
        assert!(from_setting(Some("  ")).is_ok());
    }

    /// VERIFIED: FNV-1a 64 of the 169 words of the former `vox_image.rs` in the order of the
    /// struct fields, taken before the file was removed.
    #[test]
    fn the_real_update_file_holds_the_verified_words() {
        let Some(d) = real_data() else { return };
        let words = std::iter::once(d.lfo_start)
            .chain(d.note_start)
            .chain(d.sine_ladder)
            .chain(d.sine_start)
            .chain(d.sine_gain_words)
            .chain([d.sine_base])
            .chain(d.sine_poly_words)
            .chain(d.sine_bucket.map(u32::from));
        let bytes: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
        assert_eq!(bytes.len(), 4 * 169);
        assert_eq!(
            format!("{:016x}", crate::firmware_setting::fnv1a64(&bytes)),
            "44e67b2d5ca41d51"
        );
    }

    #[test]
    fn matrix_updates_hold_the_same_words() {
        let mut first: Option<VoxData> = None;
        dsp_image::test_matrix::for_each_update(|ver, path| {
            let d = VoxData::from_file(path).unwrap_or_else(|e| panic!("v1.{}: {e}", ver % 100));
            assert_eq!(&d, first.get_or_insert_with(|| d.clone()));
        });
    }
}
