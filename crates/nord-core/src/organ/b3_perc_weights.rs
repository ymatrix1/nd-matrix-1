//! Firmware key weights of the B3 percussion partial (`--b3-percussion-weights`; on by default
//! wherever `NS4_WAVE_TABLES` names an OS update file, D1314a). Spec:
//! `docs/specs/organ-engine.md` section 3.4.3. Research:
//! `docs/research/organ-percussion-key-weights.md`.
//!
//! The image holds 128 keys x 2 harmonics (2nd, 3rd) of `u32` values (only the low byte is used).
//! The ARM percussion record sends `127 * value * 2^-19` into the window `DM 0x95241 + (n - 24)`,
//! `+ 7` for the 3rd harmonic, and the B3 processor `0x121E2B` scales the partial by it. Without
//! this option the partial takes the 4' weight of the captured drawbar rows. The table is read at
//! setup time from the user's own OS update file (D128); this module stores none of it.

use super::b3_bass_tables::AllocTables;
use super::b3_perc_response::PercPath;
use super::OrganLayer;
use crate::dsp_image::{self, cache::ImageCache};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::Arc;

/// Keys of the table.
const KEYS: usize = 128;
/// Harmonics of a row: 2nd, 3rd.
const HARMONICS: usize = 2;
const BYTES: usize = KEYS * HARMONICS * 4;

/// Weight of one table unit.
///
/// VERIFIED: `127 * 2^-19`; `value * unit` is bit exact with the 79 captured 2nd harmonic and 75
/// captured 3rd harmonic weights and the 176 words `DM 0xB44CB`
/// (`tests::the_image_table_reproduces_the_captured_weights`).
pub(super) const UNIT: f32 = 127.0 / 524_288.0;

/// Words of the window `DM 0x95241 +` that a percussion key-down writes.
const WINDOW: std::ops::RangeInclusive<i32> = 0..=78;

/// Window word of the percussion partial of `key` (the transposed key): `key - 24`, a fifth
/// higher for the 3rd harmonic, folded by octaves into the window. With `top_fold` off a word
/// outside the window is none (the partial is silent).
///
/// VERIFIED: keys 21..=108, both harmonics, write this word on the ARM
/// (`tools/arm_organ_perc.py --settle 300`, OS v1.66; `tests::every_key_writes_the_word_the_arm_writes`).
/// ASSUMED: the same rule below key 21 and above key 108; the silent rule of `top_fold` off.
pub(super) fn ring_word(key: i32, third: bool, top_fold: bool) -> Option<usize> {
    let mut k = key - 24 + if third { 7 } else { 0 };
    if top_fold {
        while k < *WINDOW.start() {
            k += 12;
        }
        while k > *WINDOW.end() {
            k -= 12;
        }
    }
    WINDOW.contains(&k).then_some(k as usize)
}

/// `bank0_CODE` byte offsets of the table for OS v1.66 and v1.68.
///
/// VERIFIED: located in both images with identical content (fingerprint below).
/// Check: `the_arm_tables_are_found_in_both_os_versions`.
const OFFSETS: [usize; 2] = [0x27_BC7C, 0x27_BFE4];
/// FNV-1a 64 of the block (a check value, not firmware content).
const TABLE_FNV: u64 = 0x238e_51d0_1963_b74f;

/// The firmware percussion key weights.
pub(super) struct B3PercWeights {
    values: Box<[u8]>,
    /// What the processor does to a weight on the way out (`b3_perc_response.rs`).
    path: PercPath,
}

// no derive: a debug dump must not print firmware table bytes
impl std::fmt::Debug for B3PercWeights {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("B3PercWeights")
    }
}

pub(super) fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The table values of an unpacked `bank0_CODE`, row major by key.
pub(super) fn table(code: &[u8]) -> Result<Box<[u8]>, String> {
    for at in OFFSETS {
        let Some(block) = code.get(at..at + BYTES) else {
            continue;
        };
        if fnv1a64(block) == TABLE_FNV {
            return Ok(block.iter().step_by(4).copied().collect());
        }
    }
    Err("B3 percussion key weight table not found (OS v1.66 and v1.68 are known)".into())
}

impl B3PercWeights {
    /// Builds a table from `values`, row major by key (`KEYS * HARMONICS` entries); `tables`
    /// give the ring repeat ratio of the output path.
    pub(super) fn new(values: &[u8], tables: &AllocTables) -> Self {
        assert_eq!(values.len(), KEYS * HARMONICS);
        Self {
            values: values.into(),
            path: PercPath::new(tables),
        }
    }

    /// The processor's path gain per ring word.
    #[inline]
    pub(super) fn path(&self) -> &PercPath {
        &self.path
    }

    /// Reads the table from an unpacked `bank0_CODE`.
    pub(super) fn from_code(code: &[u8]) -> Result<Self, String> {
        let values = table(code)?;
        Ok(Self::new(&values, &AllocTables::read(code)?))
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_code(&dsp_image::bank0_code(path)?)
    }

    /// Weight of the percussion partial of `key` (clamped to 0..=127); 0 where no window word
    /// takes it ([`ring_word`]).
    #[inline]
    pub(super) fn weight(&self, key: i32, third: bool, top_fold: bool) -> f32 {
        if ring_word(key, third, top_fold).is_none() {
            return 0.0;
        }
        let k = key.clamp(0, KEYS as i32 - 1) as usize;
        f32::from(self.values[k * HARMONICS + usize::from(third)]) * UNIT
    }
}

static CACHE: ImageCache<B3PercWeights> = ImageCache::new();

/// The table of the file `NS4_WAVE_TABLES` names; `Ok(None)` when it is unset.
pub(super) fn from_env() -> Result<Option<Arc<B3PercWeights>>, String> {
    CACHE.get(
        std::env::var(WAVE_TABLES_ENV).ok().as_deref(),
        B3PercWeights::from_file,
    )
}

/// Whether the table can be loaded: `Ok(false)` when `NS4_WAVE_TABLES` is unset, `Err` when it
/// names a file that cannot be used.
pub fn firmware_status() -> Result<bool, String> {
    from_env().map(|t| t.is_some())
}

/// [`firmware_status`] for the file `env` names (the value of `NS4_WAVE_TABLES`).
pub fn firmware_status_of(env: Option<&str>) -> Result<bool, String> {
    CACHE
        .get(env, B3PercWeights::from_file)
        .map(|t| t.is_some())
}

impl OrganLayer {
    /// Switches the firmware percussion key weights on the B3 weight path
    /// (`--b3-percussion-weights`, default on with an OS update file, D1314a). Without an OS update file the layer keeps the 4'
    /// column (D22). Setup-time call (reads the file).
    pub fn set_b3_percussion_weights(&mut self, on: bool) {
        let table = if on { self.parts.perc() } else { None };
        self.b3_weights.set_perc_weights(table);
    }

    /// `true` when the table is installed on this layer, whatever its model.
    pub fn b3_percussion_weights_loaded(&self) -> bool {
        self.b3_weights.perc_weights().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::types::NUM_TONEWHEELS;
    use crate::organ::ToneWheelSource;

    fn flat(second: u8, third: u8) -> B3PercWeights {
        let v: Vec<u8> = (0..KEYS * HARMONICS)
            .map(|i| if i % 2 == 0 { second } else { third })
            .collect();
        B3PercWeights::new(&v, &AllocTables::synthetic())
    }

    #[test]
    fn the_status_of_an_unset_or_missing_file() {
        assert_eq!(firmware_status_of(None), Ok(false));
        assert!(firmware_status_of(Some("no/such/os.zip")).is_err());
    }

    #[test]
    fn weight_reads_key_by_harmonic_inside_the_window() {
        let t = flat(100, 50);
        assert_eq!(t.weight(60, false, true), 100.0 * UNIT);
        assert_eq!(t.weight(60, true, true), 50.0 * UNIT);
        for (key, second, third) in [
            (16, false, false),
            (17, false, true),
            (23, false, true),
            (24, true, true),
            (95, true, true),
            (96, true, false),
            (102, true, false),
            (103, false, false),
            (-30, false, false),
            (300, false, false),
        ] {
            assert_eq!(t.weight(key, false, false) > 0.0, second, "2nd {key}");
            assert!(t.weight(key, false, true) > 0.0, "2nd {key}");
            assert_eq!(t.weight(key, true, false) > 0.0, third, "3rd {key}");
            assert!(t.weight(key, true, true) > 0.0, "3rd {key}");
        }
    }

    /// The ARM's key-down of every key 21..=108, both harmonics (positions in
    /// `organ-percussion-keys*.csv`, the words hashed): the code writes the same word of the
    /// window with the same weight. The earlier rule misses the keys outside the window.
    #[test]
    fn every_key_writes_the_word_the_arm_writes() {
        let csvs = [
            include_str!("../../../../docs/research/data/organ-percussion-keys-compact.csv"),
            include_str!("../../../../docs/research/data/organ-percussion-keys-3rd.csv"),
        ];
        let mut silent_before = 0;
        for (third, csv) in [false, true].into_iter().zip(csvs) {
            let mut seen = 0;
            for line in csv.lines().skip(1) {
                let f: Vec<&str> = line.split(',').collect();
                let key: i32 = f[0].parse().unwrap();
                let word = usize::from_str_radix(&f[1][2..], 16).unwrap() - 0x9_5241;
                assert_eq!(ring_word(key, third, true), Some(word), "{key} {third}");
                silent_before += usize::from(ring_word(key, third, false).is_none());
                seen += 1;
            }
            assert_eq!(seen, 88);
        }
        assert_eq!(silent_before, 22);
    }

    /// The weight words of those key-downs, hashed (key order, 2nd then 3rd). Needs the OS update
    /// file.
    #[test]
    fn every_key_sends_the_weight_the_arm_sends() {
        let Some(code) = crate::organ::b3_bass_fw::real_bank0() else {
            return;
        };
        let t = B3PercWeights::from_code(&code).unwrap();
        let bytes: Vec<u8> = [false, true]
            .into_iter()
            .flat_map(|third| (21..=108).map(move |k| (k, third)))
            .flat_map(|(k, third)| t.weight(k, third, true).to_bits().to_le_bytes())
            .collect();
        assert_eq!(fnv1a64(&bytes), 0xb9ed_5361_d4cc_a02c);
    }

    #[test]
    fn a_foreign_image_is_rejected() {
        assert!(B3PercWeights::from_code(&vec![0; 0x30_0000]).is_err());
        assert!(B3PercWeights::from_code(&[]).is_err());
    }

    /// Percussion partial of `note` alone (drawbars in), fed by a unit wheel bus.
    fn partial(table: Option<B3PercWeights>, note: u8, third: bool) -> f32 {
        let mut o = OrganLayer::new(48_000.0);
        o.tonewheel_source = ToneWheelSource::B3Wheels;
        o.percussion_enabled = true;
        o.percussion_soft = false;
        o.percussion_third_harmonic = third;
        o.drawbars = [0; 9];
        o.b3_weights.set_perc_weights(table.map(Arc::new));
        o.note_on(note);
        o.percussion_env = 1.0;
        o.sum_b3_weights(&[1.0; NUM_TONEWHEELS])
    }

    #[test]
    fn the_chain_swell_gain_reaches_the_percussion_partial() {
        use crate::organ::{swell_word, OutputLevel};
        let render = |on: bool| {
            let mut o = OrganLayer::new(48_000.0);
            o.tonewheel_source = ToneWheelSource::B3Wheels;
            o.output_level = OutputLevel::Chain;
            o.percussion_enabled = true;
            // drawbars in: the output is the percussion partial alone
            o.drawbars = [0; 9];
            o.firmware_b3_chain_swell = on;
            o.b3_weights.set_perc_weights(Some(Arc::new(flat(60, 60))));
            o.note_on(60);
            o.percussion_env = 1.0;
            o.sum_b3_weights(&[1.0; NUM_TONEWHEELS])
        };
        let g = 1.0 / crate::engine::control_laws::b3_swell_gain(swell_word(100));
        let (off, on) = (render(false), render(true));
        assert!(off > 0.0 && (on / off - g).abs() < 1e-5, "{off} {on}");
    }

    #[test]
    fn the_partial_follows_the_table_only_when_installed() {
        for third in [false, true] {
            // the same value in the table gives the same partial, twice the value twice as much
            let one = partial(Some(flat(60, 60)), 60, third);
            let two = partial(Some(flat(120, 120)), 60, third);
            assert!(one > 0.0 && (two / one - 2.0).abs() < 1e-5, "{one} {two}");
            assert_ne!(partial(None, 60, third), one);
        }
        // the harmonic picks its own column
        let t = || Some(flat(40, 80));
        let ratio = partial(t(), 60, true) / partial(t(), 60, false);
        assert!(ratio > 1.0, "{ratio}");
        // past the window: the partial sounds folded, the 4' column sounds without the table
        assert!(partial(Some(flat(200, 200)), 108, false) > 0.0);
        assert!(partial(None, 108, false) > 0.0);
    }

    #[test]
    fn layer_init_keeps_the_table_and_off_removes_it() {
        let mut old = OrganLayer::new(48_000.0);
        old.b3_weights.set_perc_weights(Some(Arc::new(flat(1, 1))));
        let mut o = OrganLayer::new(48_000.0);
        assert!(!o.b3_percussion_weights_loaded());
        o.exchange_run_switches(&mut old);
        assert!(o.b3_percussion_weights_loaded());
        o.set_b3_percussion_weights(false);
        assert!(!o.b3_percussion_weights_loaded());
    }

    /// The capture's values, as a check value only: per key 21..=108, the window weight (0 where
    /// the ARM writes none) and `DM 0xB44CB`, 2nd harmonic then 3rd (D128).
    const CAPTURE_FNV: u64 = 0x8487_fab6_9d89_d0dd;

    /// The same words from a table. `DM 0xB44CB` is twice the table value, the 2nd harmonic of
    /// the nearest key in 24..=102.
    fn capture_words(t: &B3PercWeights) -> Vec<u8> {
        let mut out = Vec::new();
        for third in [false, true] {
            let written = if third { 21..=95 } else { 24..=102 };
            for key in 21..=108 {
                let from = if third { key } else { key.clamp(24, 102) };
                let value = t.values[from as usize * HARMONICS + usize::from(third)];
                let weight = if written.contains(&key) {
                    t.weight(key, third, true)
                } else {
                    0.0
                };
                out.extend(weight.to_bits().to_le_bytes());
                out.extend((2.0 * f32::from(value) * UNIT).to_bits().to_le_bytes());
            }
        }
        out
    }

    /// Runs only where an OS update file or the unpacked image is present (local, never
    /// committed).
    #[test]
    fn the_image_table_reproduces_the_captured_weights() {
        let unpacked = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/fw_unpacked/bank0_CODE.bin"
        );
        let t = match from_env().expect("usable file") {
            Some(t) => t,
            None => {
                let Ok(code) = std::fs::read(unpacked) else {
                    nord_testskip::skip(
                        "needs the OS update file (NS4_WAVE_TABLES) or target/fw_unpacked",
                    );
                    return;
                };
                Arc::new(B3PercWeights::from_code(&code).expect("known image"))
            }
        };
        assert_eq!(fnv1a64(&capture_words(&t)), CAPTURE_FNV);
    }
}
