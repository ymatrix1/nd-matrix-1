//! The interval and partial tables of the String Res voices, read at setup from the user's OS
//! update file (D128): nothing of them is stored here.
//!
//! Layout (`docs/research/piano-resonance-voices.md` s2): 31 entries of 12 bytes (held key minus
//! struck key `i32`, partial `i32`, Q23 weight `u32`), then 11 partials of 16 bytes (semitones,
//! cents, rise time of the struck key's voice in ms, rise time of the held key's voice in ms).

use crate::dsp_image::{self, cache::ImageCache};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::Arc;

/// Number of interval entries.
pub(crate) const INTERVALS: usize = 31;
/// Number of partials.
pub(crate) const PARTIALS: usize = 11;
const INTERVAL_BYTES: usize = 12;
const PARTIAL_BYTES: usize = 16;
const BLOCK_BYTES: usize = INTERVALS * INTERVAL_BYTES + PARTIALS * PARTIAL_BYTES;
/// `bank0_CODE` byte offset of the block in OS v1.66 and v1.68. VERIFIED: the check value below
/// matches each image at its offset and the block occurs once, checked by
/// `both_os_images_hold_the_block_at_its_offset`.
const TABLE_AT: [usize; 2] = [0x2A_7438, 0x2A_77A0];
/// FNV-1a 64 of the block (a check value, not firmware content).
const BLOCK_FNV: u64 = 0x3dd5_d7a9_f75d_6e26;

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// One partial of the struck string.
#[derive(Clone, Copy, Default)]
pub(crate) struct Partial {
    pub semitones: i32,
    pub cents: i32,
    pub struck_ms: u32,
    pub held_ms: u32,
}

/// The two tables of the user's image.
pub(crate) struct ResonanceTables {
    /// `(held - struck, partial, Q23 weight)`.
    pub intervals: [(i32, usize, u32); INTERVALS],
    pub partials: [Partial; PARTIALS],
}

// no derive: a debug dump must not print firmware table values
impl std::fmt::Debug for ResonanceTables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ResonanceTables")
    }
}

impl ResonanceTables {
    /// The weight and partial of the interval `held - struck`, `None` for an unrelated one.
    pub(crate) fn interval(&self, held_minus_struck: i32) -> Option<(usize, u32)> {
        self.intervals
            .iter()
            .find(|(i, ..)| *i == held_minus_struck)
            .map(|&(_, partial, weight)| (partial, weight))
    }

    fn read(block: &[u8]) -> Self {
        let word = |at: usize| {
            let mut w = [0; 4];
            w.copy_from_slice(&block[at..at + 4]);
            u32::from_le_bytes(w)
        };
        let intervals = std::array::from_fn(|i| {
            let at = i * INTERVAL_BYTES;
            let partial = (word(at + 4) as usize).min(PARTIALS - 1);
            (word(at) as i32, partial, word(at + 8))
        });
        let partials = std::array::from_fn(|i| {
            let at = INTERVALS * INTERVAL_BYTES + i * PARTIAL_BYTES;
            Partial {
                semitones: word(at) as i32,
                cents: word(at + 4) as i32,
                struck_ms: word(at + 8),
                held_ms: word(at + 12),
            }
        });
        Self {
            intervals,
            partials,
        }
    }

    fn from_code(code: &[u8]) -> Result<Self, String> {
        TABLE_AT
            .into_iter()
            .filter_map(|at| code.get(at..at + BLOCK_BYTES))
            .find(|block| fnv1a64(block) == BLOCK_FNV)
            .map(Self::read)
            .ok_or_else(|| {
                "String Res voice tables not found (OS v1.66 and v1.68 are known)".into()
            })
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_code(&dsp_image::bank0_code(path)?)
    }
}

static CACHE: ImageCache<ResonanceTables> = ImageCache::new();

pub(super) fn from_env() -> Result<Option<Arc<ResonanceTables>>, String> {
    CACHE.get(
        std::env::var(WAVE_TABLES_ENV).ok().as_deref(),
        ResonanceTables::from_file,
    )
}

/// Whether the tables can be loaded: `Ok(false)` when `NS4_WAVE_TABLES` is unset, `Err` when it
/// names a file that cannot be used.
pub fn resonance_voices_status() -> Result<bool, String> {
    from_env().map(|t| t.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Vec<u8> {
        let mut b = vec![0u8; BLOCK_BYTES];
        b[0..4].copy_from_slice(&(-12i32).to_le_bytes());
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..12].copy_from_slice(&1000u32.to_le_bytes());
        let at = INTERVALS * INTERVAL_BYTES + PARTIAL_BYTES;
        for (k, v) in [12u32, 2, 30, 40].into_iter().enumerate() {
            b[at + 4 * k..at + 4 * k + 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn reads_intervals_and_partials() {
        let t = ResonanceTables::read(&block());
        assert_eq!(t.interval(-12), Some((1, 1000)));
        assert_eq!(t.interval(5), None);
        let p = t.partials[1];
        assert_eq!(
            (p.semitones, p.cents, p.struck_ms, p.held_ms),
            (12, 2, 30, 40)
        );
    }

    #[test]
    fn an_unknown_image_is_refused() {
        assert!(ResonanceTables::from_code(&vec![0; TABLE_AT[1] + BLOCK_BYTES]).is_err());
    }

    /// Runs only with an OS update file (`NS4_WAVE_TABLES`, local, never committed).
    #[test]
    fn the_os_image_holds_the_tables() {
        let Ok(Some(t)) = from_env() else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        assert_eq!(t.partials[0].semitones, 0);
        assert!(t.interval(-12).is_some_and(|(partial, _)| partial == 0));
    }

    /// Both OS versions hold the checked bytes at their offset, once. Skips a version whose update
    /// file is not named.
    #[test]
    fn both_os_images_hold_the_block_at_its_offset() {
        crate::fw_image_v166::assert_block_in_both_versions(
            TABLE_AT,
            BLOCK_BYTES,
            BLOCK_FNV,
            fnv1a64,
        );
    }
}
