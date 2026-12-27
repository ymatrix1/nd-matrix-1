//! The coefficient table, read at set-up from the user's OS update file (D128).

use crate::dsp_image::{self, cache::ImageCache, ldr};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::Arc;

/// Words of the table: positions `-64..=64`.
pub(super) const WORDS: usize = 129;
/// DM word address of position 0 in PNO core 2.
///
/// VERIFIED: the note-on loads `I6 = 0xB10D6` and indexes it with the position
/// (`tools/sample_vel_lle.py` `census`: the word of every run is found in this window).
const CENTRE: u32 = 0xB10D6;
/// `ldr::core_sram` index of the second PNO core.
const PNO_CORE2: usize = 1;

/// One pole coefficient per position, at the DSP frame rate.
pub struct SampleVelTable(Box<[f32; WORDS]>);

// no derive: a debug dump must not print firmware table values
impl std::fmt::Debug for SampleVelTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SampleVelTable")
    }
}

impl SampleVelTable {
    /// Reads the table from a flat SRAM image. Fails when the layout does not match: the entries
    /// rise from a small coefficient to exactly 1.
    fn from_sram(sram: &[u8]) -> Result<Self, String> {
        let mut t = Box::new([0.0_f32; WORDS]);
        for (i, v) in t.iter_mut().enumerate() {
            *v = f32::from_bits(ldr::dm_word(sram, CENTRE - 64 + i as u32));
        }
        let rising = t.windows(2).all(|w| w[1] > w[0]);
        if !(rising && t[0] > 0.0 && t[0] < 0.01 && t[WORDS - 1] == 1.0) {
            return Err("sample velocity filter table not found".into());
        }
        Ok(Self(t))
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        let at = |e: String| format!("{}: {e}", path.display());
        let (code, os_ver) = dsp_image::bank0_code_and_version(path)?;
        let pno = dsp_image::image_of(&code, dsp_image::PNO).map_err(at)?;
        dsp_image::check_pno_support("Sample velocity filter", os_ver, pno)
            .map_err(|e| at(e.to_string()))?;
        Self::from_sram(&ldr::core_sram(pno, PNO_CORE2).map_err(at)?).map_err(at)
    }

    /// The coefficient at `position` (`-64..=64`, clipped).
    pub(super) fn at(&self, position: i32) -> f32 {
        self.0[(position.clamp(-64, 64) + 64) as usize]
    }

    /// A made-up rising table, for tests without firmware.
    #[cfg(test)]
    pub(crate) fn synthetic() -> Self {
        let mut t = Box::new([0.0_f32; WORDS]);
        for (i, v) in t.iter_mut().enumerate() {
            *v = 0.005 * 200.0_f32.powf(i as f32 / (WORDS - 1) as f32);
        }
        t[WORDS - 1] = 1.0;
        Self(t)
    }
}

static CACHE: ImageCache<SampleVelTable> = ImageCache::new();

/// The table of the file `NS4_WAVE_TABLES` names, `None` when it is unset.
pub(crate) fn from_env() -> Result<Option<Arc<SampleVelTable>>, String> {
    CACHE.get(
        std::env::var(WAVE_TABLES_ENV).ok().as_deref(),
        SampleVelTable::from_file,
    )
}

/// Whether the table can be loaded: `Ok(false)` when `NS4_WAVE_TABLES` is unset, `Err` when it
/// names a file that cannot be used.
pub fn sample_vel_status() -> Result<bool, String> {
    sample_vel_status_of(std::env::var(WAVE_TABLES_ENV).ok().as_deref())
}

/// [`sample_vel_status`] for the file `path` names instead of the process environment.
pub(crate) fn sample_vel_status_of(path: Option<&str>) -> Result<bool, String> {
    CACHE
        .get(path, SampleVelTable::from_file)
        .map(|t| t.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_follows_the_path_it_is_given() {
        assert_eq!(sample_vel_status_of(None), Ok(false));
        assert!(sample_vel_status_of(Some("no-such-os-update-file")).is_err());
    }

    #[test]
    fn a_table_is_read_around_its_centre_and_a_wrong_layout_is_refused() {
        let want = SampleVelTable::synthetic();
        let mut m = vec![0u8; ldr::SRAM_BYTES];
        assert!(SampleVelTable::from_sram(&m).is_err());
        for i in 0..WORDS {
            let at = 4 * (CENTRE as usize - 64 + i);
            m[at..at + 4].copy_from_slice(&want.0[i].to_le_bytes());
        }
        let t = SampleVelTable::from_sram(&m).unwrap();
        assert_eq!(t.at(-200), want.0[0]);
        assert_eq!(t.at(0), want.0[64]);
        assert_eq!(t.at(64), 1.0);
    }

    /// Local data only (`NS4_WAVE_TABLES`): the words the running DSP held for the factory sample
    /// "Brass Section Pop 3" at key 60, velocity 30 (position 1) and 127 (position 63).
    #[test]
    fn the_os_file_gives_the_words_of_the_running_dsp() {
        let Ok(Some(t)) = from_env() else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        assert_eq!(t.at(1).to_bits(), 0x3da6_d69a);
        assert_eq!(t.at(63).to_bits(), 0x3f7a_6f37);
    }
}
