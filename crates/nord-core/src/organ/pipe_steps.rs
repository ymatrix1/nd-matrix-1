//! The firmware's own Pipe wheel steps (`--pipe-steps`, on by default with a readable OS update
//! file; `--pipe-steps off`, `--legacy-pipe-steps` and `--legacy-all` keep the 12-TET ladder).
//!
//! The default bank steps a 12-TET ladder from A4 = 440 Hz with the detune table of
//! `vibrato_bank`. The ARM instead writes one increment word per element (`0xC022D9F0`, an exact
//! and a detuned table) and the Fine Tune word, and the bank `0x122620` steps
//! `fracmul(inc, tune)` per frame (`docs/research/organ-tonewheel-bank.md`). The three tables are
//! read at setup time from the user's own OS update file (D128); this module stores none of them.

use std::path::Path;
use std::sync::Arc;

use super::b3_perc_weights::fnv1a64;
use super::firmware_bank::{cycles_per_frame, phase_step};
use super::{OrganLayer, BANK_WHEELS, FIRMWARE_FRAME_RATE_HZ};
use crate::dsp_image::{self, cache::ImageCache};
use crate::render_opts_wave::WAVE_TABLES_ENV;

/// Elements of an increment table: 92 wheels x 2 copies, element `2 w + c`.
const ELEMENTS: usize = 2 * BANK_WHEELS;
/// Entries of the Fine Tune table.
const TUNES: usize = 1001;
/// Index of 0 cent in the Fine Tune table.
///
/// VERIFIED: the handler's index is `trunc(value * 64 / 50) + 0x1F3` (`tools/arm_fine_tune.py`).
const TUNE_CENTRE: i32 = 0x1F3;

/// `bank0_CODE` offsets of (detuned increments, exact increments, Fine Tune) in v1.66 and v1.68.
///
/// VERIFIED: the three blocks have identical content in both images (fingerprints below), and the
/// v1.66 increment blocks equal `docs/research/data/arm-bank-increments.csv`.
/// Check: `the_arm_tables_are_found_in_both_os_versions`.
const OFFSETS: [[usize; 3]; 2] = [
    [0x44_3EA8, 0x44_4188, 0x27_D9D8],
    [0x44_4248, 0x44_4528, 0x27_DD40],
];
/// Byte length and FNV-1a 64 of each block (check values, not firmware content).
const BLOCKS: [(usize, u64); 3] = [
    (4 * ELEMENTS, 0x3516_8cf9_bcc3_7bed),
    (4 * ELEMENTS, 0xbfcb_a793_8585_fd95),
    (4 * TUNES, 0x8afb_502a_cee5_03f8),
];

/// The increment words and the Fine Tune table, as the ARM writes them (`value << 8`).
pub(super) struct PipeSteps {
    detuned: Box<[u32]>,
    exact: Box<[u32]>,
    tune: Box<[u32]>,
}

// no derive: a debug dump must not print firmware table words
impl std::fmt::Debug for PipeSteps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PipeSteps")
    }
}

fn words(block: &[u8]) -> Box<[u32]> {
    let (words, _) = block.as_chunks::<4>();
    words.iter().map(|b| u32::from_le_bytes(*b) << 8).collect()
}

impl PipeSteps {
    pub(super) fn from_code(code: &[u8]) -> Result<Self, String> {
        for at in OFFSETS {
            let mut found = [None, None, None];
            for ((block, &start), (len, sum)) in found.iter_mut().zip(&at).zip(BLOCKS) {
                *block = code
                    .get(start..start + len)
                    .filter(|b| fnv1a64(b) == sum)
                    .map(words);
            }
            if let [Some(detuned), Some(exact), Some(tune)] = found {
                return Ok(Self {
                    detuned,
                    exact,
                    tune,
                });
            }
        }
        Err("Pipe increment tables not found (OS v1.66 and v1.68 are known)".into())
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_code(&dsp_image::bank0_code(path)?)
    }

    /// The word the ARM writes to `DM 0xC27C5` for `fine_cents`.
    fn tune_word(&self, fine_cents: f32) -> u32 {
        let index = (fine_cents * 64.0 / 50.0) as i32 + TUNE_CENTRE;
        self.tune[index.clamp(0, TUNES as i32 - 1) as usize]
    }

    /// Phase step of one element per host frame at `fs`.
    pub(super) fn step(
        &self,
        wheel: usize,
        copy: usize,
        detuned: bool,
        fine_cents: f32,
        fs: f32,
    ) -> u32 {
        let table = if detuned { &self.detuned } else { &self.exact };
        let cycles = cycles_per_frame(table[2 * wheel + copy], self.tune_word(fine_cents));
        phase_step(cycles * FIRMWARE_FRAME_RATE_HZ, f64::from(fs))
    }

    /// Arbitrary tables for tests (not the firmware's).
    #[cfg(test)]
    pub(super) fn synthetic() -> Self {
        let ramp = |detune: u32| {
            (0..ELEMENTS)
                .map(|e| (0x6000 + 0x500 * (e as u32 / 2) + detune * (e as u32 % 2)) << 8)
                .collect()
        };
        Self {
            exact: ramp(0),
            detuned: ramp(9),
            tune: (0..TUNES)
                .map(|i| (0x3F_0000 + 0x100 * i as u32) << 8)
                .collect(),
        }
    }
}

static CACHE: ImageCache<PipeSteps> = ImageCache::new();

/// The tables of the file `NS4_WAVE_TABLES` names; `Ok(None)` when it is unset.
pub(super) fn from_env() -> Result<Option<Arc<PipeSteps>>, String> {
    CACHE.get(
        std::env::var(WAVE_TABLES_ENV).ok().as_deref(),
        PipeSteps::from_file,
    )
}

/// Whether the tables can be loaded: `Ok(false)` when `NS4_WAVE_TABLES` is unset, `Err` when it
/// names a file that cannot be used.
pub fn firmware_status() -> Result<bool, String> {
    from_env().map(|t| t.is_some())
}

/// [`firmware_status`] for a given value of `NS4_WAVE_TABLES`.
pub fn firmware_status_of(value: Option<&str>) -> Result<bool, String> {
    CACHE.get(value, PipeSteps::from_file).map(|t| t.is_some())
}

impl OrganLayer {
    /// Steps a Pipe layer's bank with the firmware's increment words (`--pipe-steps`). Without
    /// an OS update file the option stays off. On a layer that was not reserved this reads the
    /// file (setup time).
    pub fn set_pipe_steps(&mut self, on: bool) {
        let tables = if on { self.parts.pipe_steps() } else { None };
        self.set_pipe_step_tables(tables);
    }

    /// [`Self::set_pipe_steps`] with explicit tables.
    pub(super) fn set_pipe_step_tables(&mut self, tables: Option<Arc<PipeSteps>>) {
        self.pipe_steps = tables;
        self.tone_bank.invalidate();
    }

    /// `true` when the firmware steps are installed on this layer, whatever its model.
    pub fn pipe_steps_loaded(&self) -> bool {
        self.pipe_steps.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::{OrganModel, OutputLevel};

    fn render(model: OrganModel, tables: Option<Arc<PipeSteps>>, fine: f32) -> Vec<f32> {
        let mut o = OrganLayer::new(48_000.0);
        o.model = model;
        o.output_level = OutputLevel::Legacy;
        o.rotary_enabled = false;
        o.key_click_enabled = false;
        o.percussion_enabled = false;
        o.fine_tune_cents = fine;
        o.set_pipe_step_tables(tables);
        o.note_on(60);
        (0..512).map(|_| o.render_frame()[0]).collect()
    }

    #[test]
    fn the_tables_drive_the_pipe_models_only() {
        let t = Some(Arc::new(PipeSteps::synthetic()));
        for model in [OrganModel::Pipe1, OrganModel::Pipe2] {
            assert_ne!(render(model, t.clone(), 0.0), render(model, None, 0.0));
        }
        assert_eq!(
            render(OrganModel::B3, t.clone(), 0.0),
            render(OrganModel::B3, None, 0.0)
        );
        assert_ne!(
            render(OrganModel::Pipe1, t.clone(), 0.0),
            render(OrganModel::Pipe1, t, 25.0),
            "the Fine Tune word"
        );
    }

    #[test]
    fn at_the_firmware_frame_rate_a_step_is_the_bank_fracmul() {
        let t = PipeSteps::synthetic();
        let fs = FIRMWARE_FRAME_RATE_HZ as f32;
        for (wheel, copy, detuned) in [(0, 0, false), (45, 1, true), (91, 1, true)] {
            let table = if detuned { &t.detuned } else { &t.exact };
            let want = cycles_per_frame(table[2 * wheel + copy], t.tune_word(0.0));
            let got = f64::from(t.step(wheel, copy, detuned, 0.0, fs)) / 4_294_967_296.0;
            assert!((got / want - 1.0).abs() < 1e-6, "{got} {want}");
        }
        assert_eq!(t.tune_word(0.0), t.tune[TUNE_CENTRE as usize]);
        assert_eq!(t.tune_word(-400.0), t.tune[0]);
        assert_eq!(t.tune_word(400.0), t.tune[TUNES - 1]);
    }

    #[test]
    fn switching_off_restores_the_ladder() {
        let mut o = OrganLayer::new(48_000.0);
        o.model = OrganModel::Pipe1;
        o.set_pipe_step_tables(Some(Arc::new(PipeSteps::synthetic())));
        o.note_on(60);
        o.render_frame();
        assert!(o.tone_bank.firmware_steps());
        o.set_pipe_step_tables(None);
        o.render_frame();
        assert!(!o.tone_bank.firmware_steps());
    }

    #[test]
    fn a_replaced_layer_keeps_the_option() {
        let mut old = OrganLayer::new(48_000.0);
        old.set_pipe_step_tables(Some(Arc::new(PipeSteps::synthetic())));
        let mut new = OrganLayer::new(48_000.0);
        new.exchange_run_switches(&mut old);
        new.swap_engine_owned(&mut old);
        assert!(new.pipe_steps_loaded() && !old.pipe_steps_loaded());
        let mut fresh = OrganLayer::new(48_000.0);
        fresh.keep_run_switches(&mut new);
        assert!(fresh.pipe_steps_loaded(), "Layer Init keeps it");
    }

    #[test]
    fn the_status_of_an_unset_or_missing_file() {
        assert_eq!(firmware_status_of(None), Ok(false));
        assert!(firmware_status_of(Some("no/such/os.zip")).is_err());
    }

    #[test]
    fn a_code_image_without_the_tables_is_refused() {
        assert!(PipeSteps::from_code(&vec![0u8; 0x44_5000]).is_err());
        assert!(PipeSteps::from_code(&[]).is_err());
    }

    #[test]
    fn the_users_os_file_holds_a_ladder_within_a_cent_of_the_default() {
        let Some(path) = std::env::var_os(WAVE_TABLES_ENV) else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let t = PipeSteps::from_file(Path::new(&path)).unwrap();
        assert_eq!(
            t.tune_word(0.0),
            super::super::firmware_bank::ARM_DEFAULT_TUNE_WORD
        );
        let fs = FIRMWARE_FRAME_RATE_HZ as f32;
        for wheel in 0..BANK_WHEELS {
            let hz = f64::from(t.step(wheel, 0, false, 0.0, fs)) * FIRMWARE_FRAME_RATE_HZ
                / 4_294_967_296.0;
            let ladder = super::super::wheel_hz(wheel.min(90), 0.0)
                * if wheel > 90 {
                    2f64.powf(1.0 / 12.0)
                } else {
                    1.0
                };
            let cents = 1200.0 * (hz / ladder).log2();
            assert!(cents.abs() < 2.0, "wheel {wheel}: {cents} cent");
        }
    }
}
