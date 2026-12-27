//! The waveform of the `Pipe2` model: the second half of the bank's wave table (on by default
//! with a readable OS update file, D1314b).
//!
//! The PNO core 1 bank `0x122620` reads pairs `(x, y)` from the table at DM `0xC042B` and writes
//! two arrays; the mix stage of `Pipe1` takes the x array and the one of `Pipe2` the y array
//! (`docs/research/organ-model-paths.md`: `DM(0x9594E)` = `0xC24E5` or `0xC2655`). The x wave is a
//! five harmonic sum this crate synthesizes (`firmware_bank::firmware_wave_x`); the y wave has no
//! closed form, so it is read from the user's own OS update file when the option is switched on
//! and dropped with it (D128). Without the file `Pipe2` keeps the x wave.

use std::path::Path;
use std::sync::Arc;

use super::firmware_bank::{shared_x_table, TABLE_LEN};
use super::OrganLayer;
use crate::dsp_image::{self, cache::ImageCache, ldr};
use crate::render_opts_wave::WAVE_TABLES_ENV;

/// DM address of the `(x, y)` pairs.
///
/// VERIFIED: `docs/research/organ-tonewheel-bank.md` s2.1 (40 oracle calls, 0 differing words).
/// Check: `the_users_os_file_holds_a_second_wave`.
const WAVE_DM: u32 = 0xC_042B;
/// Largest difference between the image's x entries and the synthesized x table that still counts
/// as the same layout.
///
/// VERIFIED: the v1.66 image differs by 7.8e-8 at most (`firmware_bank::X_HARMONIC_DB`).
/// Check: `the_users_os_file_holds_a_second_wave`.
const X_GUARD: f32 = 1e-6;

/// The y table of a flat PNO core 1 SRAM image. The x entries beside it must be the x wave.
fn from_sram(sram: &[u8]) -> Result<Arc<[f32]>, String> {
    let word = |a: u32| f32::from_bits(ldr::dm_word(sram, a));
    let x = shared_x_table();
    let mut y = Vec::with_capacity(TABLE_LEN);
    for (i, &want) in x.iter().enumerate() {
        let at = WAVE_DM + 2 * i as u32;
        let (got, v) = (word(at), word(at + 1));
        // a NaN fails both comparisons
        if (got - want).abs() > X_GUARD || v.is_nan() || v.abs() > 1.0 + X_GUARD {
            return Err(format!(
                "Pipe 2 wave: entry {i} of the table is not the bank's wave pair"
            ));
        }
        y.push(v);
    }
    Ok(y.into())
}

/// The table of the user's OS update file `path`.
fn from_file(path: &Path) -> Result<Arc<[f32]>, String> {
    let (code, os_ver) = dsp_image::bank0_code_and_version(path)?;
    let pno = dsp_image::image_of(&code, dsp_image::PNO)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    dsp_image::check_pno_support("Pipe 2 wave", os_ver, pno)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let sram = ldr::core_sram(pno, 0).map_err(|e| format!("{}: {e}", path.display()))?;
    from_sram(&sram).map_err(|e| format!("{}: {e}", path.display()))
}

static CACHE: ImageCache<Arc<[f32]>> = ImageCache::new();

/// The table named by `NS4_WAVE_TABLES`: `Ok(None)` when it is unset (setup time only).
pub(super) fn from_env() -> Result<Option<Arc<[f32]>>, String> {
    from_setting(std::env::var(WAVE_TABLES_ENV).ok().as_deref())
}

fn from_setting(value: Option<&str>) -> Result<Option<Arc<[f32]>>, String> {
    let table = CACHE.get(value, from_file)?;
    Ok(table.map(|t| Arc::clone(&*t)))
}

/// Whether the `Pipe2` wave can be loaded: `Ok(false)` when no OS update file is named, `Err` with
/// the reason when the named file cannot be used.
pub fn firmware_status() -> Result<bool, String> {
    from_env().map(|t| t.is_some())
}

/// [`firmware_status`] of an explicit `NS4_WAVE_TABLES` value.
pub fn firmware_status_of(value: Option<&str>) -> Result<bool, String> {
    from_setting(value).map(|t| t.is_some())
}

impl OrganLayer {
    /// Gives the `Pipe2` model the firmware's y wave (`--pipe2-wave on`). Without an OS update file
    /// the option stays off. On a layer that was not reserved this reads the file (setup time).
    pub fn set_pipe2_wave(&mut self, on: bool) {
        let table = if on { self.parts.pipe2() } else { None };
        self.set_pipe2_table(table);
    }

    /// [`Self::set_pipe2_wave`] with an explicit table.
    pub(super) fn set_pipe2_table(&mut self, table: Option<Arc<[f32]>>) {
        self.tone_bank.set_alt_table(table);
    }

    /// `true` when the y wave is installed on this layer, whatever its model.
    pub fn pipe2_wave_loaded(&self) -> bool {
        self.tone_bank.alt_table().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::{OrganModel, OutputLevel};

    /// An arbitrary second wave for tests (not the firmware's).
    fn test_wave() -> Arc<[f32]> {
        (0..TABLE_LEN)
            .map(|i| (std::f32::consts::TAU * 3.0 * i as f32 / TABLE_LEN as f32).sin())
            .collect::<Vec<_>>()
            .into()
    }

    fn sram(x: &[f32], y: &[f32]) -> Vec<u8> {
        let mut sram = vec![0u8; ldr::SRAM_BYTES];
        for (i, (a, b)) in x.iter().zip(y).enumerate() {
            for (k, v) in [a, b].into_iter().enumerate() {
                let at = 4 * (WAVE_DM as usize + 2 * i + k);
                sram[at..at + 4].copy_from_slice(&v.to_bits().to_le_bytes());
            }
        }
        sram
    }

    #[test]
    fn the_y_entries_are_read_beside_a_matching_x_wave() {
        let y = test_wave();
        let got = from_sram(&sram(&shared_x_table(), &y)).unwrap();
        assert_eq!(&got[..], &y[..]);
    }

    #[test]
    fn a_table_without_the_x_wave_is_refused() {
        let y = test_wave();
        assert!(from_sram(&sram(&y, &y)).is_err());
        assert!(from_sram(&vec![0u8; ldr::SRAM_BYTES]).is_err());
    }

    #[test]
    fn no_file_named_means_no_table() {
        assert!(from_setting(None).unwrap().is_none());
        assert!(from_setting(Some("/nonexistent/os.bin")).is_err());
    }

    #[test]
    fn the_users_os_file_holds_a_second_wave() {
        let Some(path) = std::env::var_os(WAVE_TABLES_ENV) else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let y = from_file(Path::new(&path)).unwrap();
        let x = shared_x_table();
        assert_eq!(y.len(), x.len());
        assert!(y.iter().zip(x.iter()).any(|(a, b)| (a - b).abs() > 0.1));
    }

    fn render(model: OrganModel, table: Option<Arc<[f32]>>) -> Vec<f32> {
        let mut o = OrganLayer::new(48_000.0);
        o.model = model;
        o.output_level = OutputLevel::Legacy;
        o.rotary_enabled = false;
        o.key_click_enabled = false;
        o.percussion_enabled = false;
        o.set_pipe2_table(table);
        o.note_on(60);
        (0..512).map(|_| o.render_frame()[0]).collect()
    }

    #[test]
    fn the_table_changes_pipe2_only() {
        let t = Some(test_wave());
        assert_ne!(
            render(OrganModel::Pipe2, t.clone()),
            render(OrganModel::Pipe2, None)
        );
        assert_eq!(
            render(OrganModel::Pipe1, t.clone()),
            render(OrganModel::Pipe1, None)
        );
        assert_eq!(render(OrganModel::B3, t), render(OrganModel::B3, None));
    }

    /// The option is a run switch: every path that replaces a layer exchanges the switches and
    /// then hands over the engine-owned parts, and the table must end on the incoming layer.
    #[test]
    fn a_replaced_layer_keeps_the_option() {
        let mut old = OrganLayer::new(48_000.0);
        old.set_pipe2_table(Some(test_wave()));
        let mut new = OrganLayer::new(48_000.0);
        new.exchange_run_switches(&mut old);
        new.swap_engine_owned(&mut old);
        assert!(new.pipe2_wave_loaded() && !old.pipe2_wave_loaded());
    }
}
