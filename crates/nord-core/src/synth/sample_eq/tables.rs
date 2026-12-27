//! The coefficient rows, read at set-up from the user's OS update file (D128).

use crate::dsp_image::{self, cache::ImageCache};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::Arc;

/// Entries of one row.
pub(super) const STEPS: usize = 128;
/// Rows of one width: `A, B, A', B', C, C'` (gain cut / boost, damping, frequency).
pub(super) const ROWS: usize = 6;
/// Widths the chunk selects.
const SETS: usize = 3;
const BYTES: usize = SETS * ROWS * STEPS * 4;
/// VERIFIED: offset of the bank in `bank0_CODE` of OS v1.66 (`tools/arm_swept_bank_law.py`
/// `verify`); [`dsp_image::locate_tables`] finds it elsewhere by content.
const BANK_AT: u32 = 0x2F_730C;
/// Rolling hash of the bank (a check value, not firmware content). VERIFIED: the v1.66 file gives
/// it, test `the_os_file_gives_the_rows_of_the_bank` under `NS4_WAVE_TABLES`.
const BANK_HASH: u64 = 0xae0a_f08c_53fd_42b0;

/// `rows[set][row][index]`.
pub struct SampleEqTables {
    pub(super) rows: Box<[[[f32; STEPS]; ROWS]; SETS]>,
}

// no derive: a debug dump must not print firmware table values
impl std::fmt::Debug for SampleEqTables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SampleEqTables")
    }
}

impl SampleEqTables {
    fn from_bank(bank: &[u8]) -> Self {
        let mut rows = Box::new([[[0.0; STEPS]; ROWS]; SETS]);
        for (at, word) in bank.as_chunks::<4>().0.iter().take(BYTES / 4).enumerate() {
            rows[at / (ROWS * STEPS)][at / STEPS % ROWS][at % STEPS] = f32::from_le_bytes(*word);
        }
        Self { rows }
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        let code = dsp_image::bank0_code(path)?;
        let at = dsp_image::locate_tables(&code, &[(BANK_AT, BYTES, BANK_HASH)])?[0];
        Ok(Self::from_bank(&code[at..at + BYTES]))
    }

    /// Rows made of smooth synthetic ramps, for tests without firmware.
    #[cfg(test)]
    pub(crate) fn synthetic() -> Self {
        let mut bank = Vec::with_capacity(BYTES);
        for _ in 0..SETS {
            for row in 0..ROWS {
                for i in 0..STEPS {
                    let t = i as f32 / (STEPS - 1) as f32;
                    let v = match row {
                        0 => 2.0 - t,
                        1 => 0.5 - 0.1 * t,
                        2 => 2.0 - t,
                        3 => 0.5 - 0.1 * t,
                        _ => 0.01 + 0.5 * t * t,
                    };
                    bank.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
        Self::from_bank(&bank)
    }
}

static CACHE: ImageCache<SampleEqTables> = ImageCache::new();

/// The tables of the file `NS4_WAVE_TABLES` names, `None` when it is unset.
pub(crate) fn from_env() -> Result<Option<Arc<SampleEqTables>>, String> {
    CACHE.get(
        std::env::var(WAVE_TABLES_ENV).ok().as_deref(),
        SampleEqTables::from_file,
    )
}

/// Whether the rows can be loaded: `Ok(false)` when `NS4_WAVE_TABLES` is unset, `Err` when it
/// names a file that cannot be used.
pub fn sample_eq_status() -> Result<bool, String> {
    sample_eq_status_of(std::env::var(WAVE_TABLES_ENV).ok().as_deref())
}

/// [`sample_eq_status`] for the file `path` names instead of the process environment.
pub(crate) fn sample_eq_status_of(path: Option<&str>) -> Result<bool, String> {
    CACHE
        .get(path, SampleEqTables::from_file)
        .map(|t| t.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_follows_the_path_it_is_given() {
        assert_eq!(sample_eq_status_of(None), Ok(false));
        assert!(sample_eq_status_of(Some("no-such-os-update-file")).is_err());
    }

    #[test]
    fn rows_are_stored_set_by_set_and_row_by_row() {
        let t = SampleEqTables::synthetic();
        assert_eq!(t.rows[0][0][0], 2.0);
        assert_eq!(t.rows[2][1][127], 0.4);
        assert!(t.rows[1][4][127] > t.rows[1][4][0]);
    }

    /// Local data only (`NS4_WAVE_TABLES`): the located bank has the facts of the research note.
    #[test]
    fn the_os_file_gives_the_rows_of_the_bank() {
        let Ok(Some(t)) = from_env() else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        for set in 0..SETS {
            let freq = &t.rows[set][4];
            assert!(freq.windows(2).all(|w| w[1] > w[0]), "set {set}");
            assert!(freq[0] > 0.009 && freq[127] < 1.1);
        }
        // boost damping at step 64 of the three widths (`fx-swept-bank-eq.md` s3)
        for (set, q) in [(1, 0.68), (0, 0.34), (2, 0.17)] {
            assert!((t.rows[set][3][64] - q).abs() < 0.01, "set {set}");
        }
    }
}
