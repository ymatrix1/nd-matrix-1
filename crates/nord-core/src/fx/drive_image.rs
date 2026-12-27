//! The three tables of the firmware Amp drive stage (`0x1228CF`), read at setup time from the
//! user's own OS update file (D128). Nothing is stored; without a file there are no firmware drive
//! stages and the chain runs the level matched stand-in of `drive_fallback.rs` and
//! `drive_fallback_eq.rs` (D1371).
//!
//! | Table | DM (FX core image) | Words | Role (EMPIRICAL, position in the routine) |
//! |---|---|---|---|
//! | `A` | `ctx[-0x15] = 0xE0802` | 129 | drive gain, rises 0.0037 to 0.698 |
//! | `B` | `ctx[-0x14] = 0xE0883` | 129 | post-shaper gain, falls 0.126 to 0.0033 |
//! | `C` | `ctx[2] = 0xE0200`, index `-512 ..= 512` | 1025 | waveshaper, +0.31 / -1.0 |
//!
//! VERIFIED: loader data of the PNO image core 0 (download index 1) at byte `4 * address`; the
//! words of the v1.66 file equal the former tracked `fw_drive_tables.rs`, 0 differing
//! (`the_real_update_file_holds_the_verified_words`).

use crate::dsp_image::{self, cache::ImageCache, ldr};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::OnceLock;

/// Entries of `A` and `B` (`index = phase >> 24`, `0 ..= 128`).
pub(super) const GAIN_LEN: usize = 129;
/// Entries of the waveshaper `C`.
pub(super) const SHAPER_LEN: usize = 1025;
/// Index of `C` for the field value 0.
pub(super) const C_CENTER: usize = 512;

/// DM addresses of the first entry of each table (`docs/research/fx-type-map.md` s8).
const A_ADDR: u32 = 0xE_0802;
const B_ADDR: u32 = 0xE_0883;
const C_ADDR: u32 = 0xE_0000;

/// The drive stage tables as floats.
#[derive(Debug, Clone)]
pub(super) struct DriveImage {
    pub(super) a: [f32; GAIN_LEN],
    pub(super) b: [f32; GAIN_LEN],
    pub(super) c: [f32; SHAPER_LEN],
}

impl DriveImage {
    fn from_sram(sram: &[u8]) -> Result<Self, String> {
        let word = |a: u32, k: usize| f32::from_bits(ldr::dm_word(sram, a + k as u32));
        let t = Self {
            a: std::array::from_fn(|k| word(A_ADDR, k)),
            b: std::array::from_fn(|k| word(B_ADDR, k)),
            c: std::array::from_fn(|k| word(C_ADDR, k)),
        };
        if t.a.iter().chain(&t.b).chain(&t.c).any(|v| !v.is_finite()) {
            return Err("Amp drive tables: not finite float words".into());
        }
        Ok(t)
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        let at = |e: String| format!("{}: {e}", path.display());
        let (code, os_ver) = dsp_image::bank0_code_and_version(path)?;
        let pno = dsp_image::image_of(&code, dsp_image::PNO).map_err(at)?;
        dsp_image::check_pno_support("Amp drive", os_ver, pno).map_err(|e| at(e.to_string()))?;
        Self::from_sram(&ldr::core_sram(pno, 0).map_err(at)?).map_err(at)
    }

    /// Made-up tables with the shapes of the real ones (tests only, no firmware values).
    #[cfg(test)]
    fn synthetic() -> Self {
        Self {
            a: std::array::from_fn(|k| 0.004 + 0.7 * k as f32 / 128.0),
            b: std::array::from_fn(|k| 0.12 - 0.1 * k as f32 / 128.0),
            c: std::array::from_fn(|k| {
                let x = (k as f32 - 512.0) / 128.0;
                if x < 0.0 {
                    x.tanh()
                } else {
                    0.3 * x.tanh()
                }
            }),
        }
    }
}

static CACHE: ImageCache<DriveImage> = ImageCache::new();
static TABLES: OnceLock<DriveImage> = OnceLock::new();

/// The loaded tables. Lock free, for any thread.
pub(super) fn get() -> Option<&'static DriveImage> {
    TABLES.get()
}

/// Loads the tables of the file named by `NS4_WAVE_TABLES`, if any. Setup time only: reads the
/// file; a file that cannot be used leaves the fallback.
pub(super) fn load_from_env() {
    if TABLES.get().is_some() {
        return;
    }
    let env = std::env::var(WAVE_TABLES_ENV).ok();
    if let Ok(Some(t)) = CACHE.get(env.as_deref(), DriveImage::from_file) {
        let _ = TABLES.set((*t).clone());
    }
}

/// The tables of a new FX chain (setup time only). Unit tests of this crate fall back to made-up
/// tables so that they run the stages without an update file.
pub(super) fn for_new_chain() -> Option<&'static DriveImage> {
    #[cfg(test)]
    return Some(test_tables());
    #[cfg(not(test))]
    {
        load_from_env();
        get()
    }
}

/// Whether the firmware drive tables are loaded in this process.
pub fn loaded() -> bool {
    get().is_some()
}

/// Loads the tables of the update file at `path` for chains built afterwards, for hosts that
/// cannot set `NS4_WAVE_TABLES` (the plugin). The first loaded set stays. Setup time only.
pub fn install_from(path: &Path) -> Result<(), String> {
    if TABLES.get().is_none() {
        let t = DriveImage::from_file(path)?;
        let _ = TABLES.set(t);
    }
    Ok(())
}

/// Tables for unit tests: the user's file when `NS4_WAVE_TABLES` names one, else made-up ones.
#[cfg(test)]
pub(super) fn test_tables() -> &'static DriveImage {
    static SYNTHETIC: OnceLock<DriveImage> = OnceLock::new();
    load_from_env();
    get().unwrap_or_else(|| SYNTHETIC.get_or_init(DriveImage::synthetic))
}

/// The firmware tables, or `None` with a note (tests that compare against the firmware skip by
/// absence, never `#[ignore]`).
#[cfg(test)]
#[track_caller]
pub(super) fn real_tables() -> Option<&'static DriveImage> {
    load_from_env();
    if get().is_none() {
        nord_testskip::skip(format_args!(
            "{WAVE_TABLES_ENV} unset: needs the OS update file"
        ));
    }
    get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_comes_from_its_address() {
        let mut sram = vec![0u8; ldr::SRAM_BYTES];
        fn put(sram: &mut [u8], a: u32, v: f32) {
            sram[4 * a as usize..4 * a as usize + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (addr, v) in [(A_ADDR, 1.0), (B_ADDR + 128, 2.0), (C_ADDR + 1024, 3.0)] {
            put(&mut sram, addr, v);
        }
        let t = DriveImage::from_sram(&sram).unwrap();
        assert_eq!((t.a[0], t.b[128], t.c[1024]), (1.0, 2.0, 3.0));
        put(&mut sram, C_ADDR, f32::NAN);
        assert!(DriveImage::from_sram(&sram).is_err());
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let e = DriveImage::from_file(Path::new("no/such/amp.exe")).unwrap_err();
        assert!(e.contains("no/such/amp.exe"), "{e}");
    }

    /// VERIFIED: FNV-1a 64 of the words of the former `fw_drive_tables.rs` (`A`, `B`, `C`).
    #[test]
    fn the_real_update_file_holds_the_verified_words() {
        let Some(t) = real_tables() else { return };
        let bytes: Vec<u8> =
            t.a.iter()
                .chain(&t.b)
                .chain(&t.c)
                .flat_map(|v| v.to_bits().to_le_bytes())
                .collect();
        assert_eq!(
            format!("{:016x}", crate::firmware_setting::fnv1a64(&bytes)),
            "b500a56807ec28d0"
        );
        assert_eq!(t.c[C_CENTER], 0.0);
    }
}
