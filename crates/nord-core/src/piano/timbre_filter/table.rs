//! The filter rows: where they are in the OS update file, how they are read and handed to the
//! piano layers.

use std::path::Path;
use std::sync::Arc;

use crate::dsp_image::{self, cache::ImageCache};
use crate::engine::Stage4Engine;

/// Filter rows of the table: modes `0..=0x1A`.
///
/// VERIFIED: the filter requests of modes `0x10..=0x1A` send their rows (`tools/arm_piano_timbre.py
/// filter`). ASSUMED: that no mode above `0x1A` is selected (disassembly, `piano-timbre-gain.md` s2).
pub(super) const MODES: usize = 0x1B;
/// VERIFIED: sections `1..=11` of the DSP block come from the row (`piano-timbre-gain.md` s7.1,
/// `tools/arm_piano_timbre.py filter`: 0 words differ).
pub(super) const SECTIONS: usize = 11;
/// VERIFIED: coefficient words of one section in the row (same check as [`SECTIONS`]).
/// Checked by `tests::the_os_table_has_the_recorded_response`, `tools/arm_piano_timbre.py`
/// (`filter`).
const WORDS: usize = 5;
/// VERIFIED: 55 words per mode (`tools/arm_piano_timbre.py filter`).
const ROW_BYTES: usize = SECTIONS * WORDS * 4;
/// VERIFIED: size of the whole table, derived from [`MODES`] and [`ROW_BYTES`].
/// Checked by `tests::the_os_table_has_the_recorded_response`, `tools/arm_piano_timbre.py`
/// (`filter`).
pub(super) const BYTES: usize = MODES * ROW_BYTES;
/// `bank0_CODE` byte offsets of the table for OS v1.66 and v1.68.
///
/// VERIFIED: located in both images, content identical (fingerprint below), checked by
/// `both_os_images_hold_the_block_at_its_offset`.
pub(super) const OFFSETS: [usize; 2] = [0x2A_E850, 0x2A_EBB8];
/// FNV-1a 64 of the 27 rows (a check value, not firmware content).
///
/// VERIFIED: equal for the v1.66 and v1.68 rows, checked by
/// `both_os_images_hold_the_block_at_its_offset`.
const TABLE_FNV: u64 = 0x3633_eb46_ad78_94cd;

/// Firmware words of one biquad section, `b0, b1, a1, b2, a2`.
pub(super) type Words = [f32; WORDS];

/// The filter rows, indexed by the firmware timbre mode.
pub struct TimbreFilterTable {
    pub(super) rows: [[Words; SECTIONS]; MODES],
}

// no derive: a debug dump must not print firmware table words
impl std::fmt::Debug for TimbreFilterTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TimbreFilterTable")
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl TimbreFilterTable {
    /// Reads the table from an unpacked `bank0_CODE`.
    pub fn from_code(code: &[u8]) -> Result<Self, String> {
        for at in OFFSETS {
            let Some(block) = code.get(at..at + BYTES) else {
                continue;
            };
            if fnv1a64(block) != TABLE_FNV {
                continue;
            }
            let word =
                |i: usize| f32::from_le_bytes([block[i], block[i + 1], block[i + 2], block[i + 3]]);
            let rows = std::array::from_fn(|mode| {
                let row = mode * ROW_BYTES;
                std::array::from_fn(|s| std::array::from_fn(|w| word(row + 4 * (WORDS * s + w))))
            });
            return Ok(Self { rows });
        }
        Err("Piano timbre filter table not found (OS v1.66 and v1.68 are known)".into())
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_code(&dsp_image::bank0_code(path)?)
    }
}

static CACHE: ImageCache<TimbreFilterTable> = ImageCache::new();

/// The table of the file `value` names (the `NS4_WAVE_TABLES` text), read once per file; `Ok(None)`
/// when no file is named. Setup time only: it can read the file and takes a lock.
pub fn load(value: Option<&str>) -> Result<Option<Arc<TimbreFilterTable>>, String> {
    CACHE.get(value, TimbreFilterTable::from_file)
}

/// With the switch on, hands the table to the piano layers ([`attach`]). Setup time only.
pub(crate) fn apply(engine: &mut Stage4Engine, on: bool, env: Option<&str>) {
    if on {
        attach(engine, env);
    }
}

/// Reads the table and hands it to both piano layers, where it waits for the switch: a real-time
/// host moves the switch with `apply_exact` on the audio thread, which reads no file, so
/// `Stage4Engine::reserve_audio_stages` calls this while the engine is built. Without a usable file
/// the layers keep the engine contour.
pub(crate) fn attach(engine: &mut Stage4Engine, env: Option<&str>) {
    let Ok(Some(table)) = load(env) else {
        return;
    };
    engine.piano_a.set_timbre_filter_table(Some(table.clone()));
    engine.piano_b.set_timbre_filter_table(Some(table));
}

#[cfg(test)]
mod tests {
    use super::super::support::*;
    use super::super::{Biquad, CLAV_MODES};
    use super::*;
    use crate::organ::FIRMWARE_FRAME_RATE_HZ;
    use crate::render_opts_wave::WAVE_TABLES_ENV;

    #[test]
    fn unknown_images_are_rejected() {
        for code in [vec![0u8; 16], vec![0u8; OFFSETS[1] + BYTES]] {
            let err = TimbreFilterTable::from_code(&code).unwrap_err();
            assert!(err.contains("not found"), "{err}");
        }
    }

    #[test]
    fn no_named_file_installs_nothing() {
        let mut e = Stage4Engine::new(48_000.0);
        attach(&mut e, None);
        apply(&mut e, true, Some("  "));
        assert!(e.piano_a.timbre_filter.table.is_none());
    }

    /// The standalone and the plugin build the engine, then move the switch with `apply_exact`.
    /// Needs the user's OS update file.
    #[test]
    fn a_reserved_engine_takes_the_switch_from_apply_exact() {
        if std::env::var_os(WAVE_TABLES_ENV).is_none() {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        }
        let mut e = Stage4Engine::new(48_000.0);
        assert!(e.piano_a.timbre_filter.table.is_none());
        e.reserve_audio_stages();
        let o = crate::render_opts::FirmwareOptions {
            piano_timbre_gain: true,
            ..Default::default()
        };
        o.apply_exact(&mut e);
        for piano in [&e.piano_a, &e.piano_b] {
            assert!(piano.firmware_timbre_gain);
            assert!(piano.timbre_filter.table.is_some());
        }
    }

    /// Runs only with an OS update file (`NS4_WAVE_TABLES`, local, never committed).
    #[test]
    fn the_os_table_has_the_recorded_response() {
        let Ok(file) = std::env::var(WAVE_TABLES_ENV) else {
            nord_testskip::skip(
                "NS4_WAVE_TABLES unset: skipping a test that needs the OS update file",
            );
            return;
        };
        let table = load(Some(&file)).unwrap().unwrap();
        let csv =
            include_str!("../../../../../docs/research/data/piano-timbre-filter-response.csv");
        let mut lines = csv.lines().filter(|l| !l.starts_with('#'));
        let freqs: Vec<f64> = lines
            .next()
            .unwrap()
            .split(',')
            .skip(1)
            .map(|f| f.parse().unwrap())
            .collect();
        let mut rows = 0;
        for line in lines {
            let fields: Vec<&str> = line.split(',').collect();
            let mode: usize = fields[0].parse().unwrap();
            for (f, want) in freqs.iter().zip(&fields[1..]) {
                let w = std::f64::consts::TAU * f / FIRMWARE_FRAME_RATE_HZ;
                let h: f64 = table.rows[mode]
                    .iter()
                    .map(|&words| magnitude(Biquad::retuned(words, 0.0), w))
                    .product();
                let (db, want) = (20.0 * h.log10(), want.parse::<f64>().unwrap());
                assert!(
                    (db - want).abs() < 0.02,
                    "mode {mode:#x} at {f} Hz: {db} != {want}"
                );
            }
            rows += 1;
        }
        assert_eq!(rows, CLAV_MODES.len() + MODES - 0x10);
    }

    /// Both OS versions hold the checked bytes at their offset, once. Skips a version whose update
    /// file is not named.
    #[test]
    fn both_os_images_hold_the_block_at_its_offset() {
        crate::fw_image_v166::assert_block_in_both_versions(OFFSETS, BYTES, TABLE_FNV, fnv1a64);
    }
}
