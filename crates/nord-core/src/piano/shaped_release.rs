//! The release of a shaped-type sound (electric pianos, Wurlitzers, Clavinet) as the firmware
//! drives it. On by default where an OS update file is named: Clavinet sounds since D1862
//! (`--legacy-piano-clav-release` turns it off), the others since D2162
//! (`--legacy-piano-shaped-release`). Research: `docs/research/piano-shaped-release.md`.
//!
//! At key-up the ARM writes `F14 = A[code] / 2^23`, `F12 = -B[code] / 2^23` and `F16 = 1` to the
//! note's SMP records, `code` being the per-key release code of the sound and `A`, `B` two tables
//! of 50 words in its image. Each SMP update then does `u = max(F12 + F14 u, 0)` and multiplies
//! the voice gain by `u` ([`super::smp_slew`]). VERIFIED (ARM runs,
//! `tools/arm_piano_shaped_release.py`): the two words equal the table entries for EP1,
//! Wurlitzer 1 and Clavinet D6 at three notes each. Codes from 50 on release exponentially
//! instead. The code is that of the sounding key, Octave Shift included. VERIFIED (ARM runs,
//! `tools/arm_piano_shaped_release.py --octave`). The tables are read at setup from the user's OS update file (D128); nothing of them
//! is stored here.

use super::npno_level::NpnoLevel;
use super::PianoLayer;
use crate::dsp_image::{self, cache::ImageCache};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::Arc;

/// Number of codes the tables cover.
pub(crate) const CODES: usize = 50;
/// `bank0_CODE` byte offset of `A`, followed by `B` (OS v1.66, v1.68). VERIFIED: the fingerprint
/// below matches both images (`both_os_images_hold_the_block_at_its_offset`).
const TABLE_AT: [usize; 2] = [0x2A_E154, 0x2A_E4BC];
const TABLE_BYTES: usize = 2 * CODES * 4;
/// FNV-1a 64 of the two tables (a check value, not firmware content).
const TABLE_FNV: u64 = 0x46b0_9b9d_6a5e_cdce;
/// VERIFIED: class byte `0x44` of the factory Clavinet (`Clavinet D6`), as read by
/// `tools/arm_piano_shaped_release.py` runs of it.
const CLASS_CLAVINET: u8 = 4;
/// The words are Q23.
const Q23: f64 = 8_388_608.0;

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The two tables of the user's image.
pub(crate) struct ShapedTables {
    a: [u32; CODES],
    b: [u32; CODES],
}

// no derive: a debug dump must not print firmware table values
impl std::fmt::Debug for ShapedTables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ShapedTables")
    }
}

impl ShapedTables {
    fn read(block: &[u8]) -> Self {
        let word = |i: usize| {
            let mut w = [0; 4];
            w.copy_from_slice(&block[4 * i..4 * i + 4]);
            u32::from_le_bytes(w)
        };
        Self {
            a: std::array::from_fn(word),
            b: std::array::from_fn(|i| word(CODES + i)),
        }
    }

    fn from_code(code: &[u8]) -> Result<Self, String> {
        TABLE_AT
            .into_iter()
            .filter_map(|at| code.get(at..at + TABLE_BYTES))
            .find(|block| fnv1a64(block) == TABLE_FNV)
            .map(Self::read)
            .ok_or_else(|| "shaped release tables not found (OS v1.66 and v1.68 are known)".into())
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_code(&dsp_image::bank0_code(path)?)
    }
}

static CACHE: ImageCache<ShapedTables> = ImageCache::new();

fn from_env() -> Result<Option<Arc<ShapedTables>>, String> {
    CACHE.get(
        std::env::var(WAVE_TABLES_ENV).ok().as_deref(),
        ShapedTables::from_file,
    )
}

/// Whether the tables can be loaded: `Ok(false)` when `NS4_WAVE_TABLES` is unset, `Err` when it
/// names a file that cannot be used.
pub fn shaped_release_status() -> Result<bool, String> {
    from_env().map(|t| t.is_some())
}

/// The fall of one released voice.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ShapedFall {
    f12: f64,
    f14: f64,
    u: f64,
    /// Record updates per output sample: one per two frames of the DSP.
    /// VERIFIED: the SMP image updates each voice record every second audio interrupt
    /// (`tools/arm_smp_slew_init.py`, `docs/research/smp-slew.md` s1) and the interrupt runs at
    /// the DSP frame rate (`tools/smp_tap_report.py rate`, `docs/research/smp-interrupt-rate.md`
    /// s2), within the 0.6 cent of that pitch measurement.
    step: f64,
    acc: f64,
}

impl ShapedFall {
    fn new(tables: &ShapedTables, code: usize, sample_rate: f32) -> Self {
        Self {
            f12: -f64::from(tables.b[code]) / Q23,
            f14: f64::from(tables.a[code]) / Q23,
            u: 1.0,
            step: crate::organ::FIRMWARE_FRAME_RATE_HZ / 2.0 / f64::from(sample_rate),
            acc: 0.0,
        }
    }

    /// The factor the voice envelope takes over this output sample.
    #[inline]
    pub(crate) fn tick(&mut self) -> f32 {
        self.acc += self.step;
        let mut factor = 1.0;
        while self.acc >= 1.0 {
            self.acc -= 1.0;
            self.u = (self.f12 + self.f14 * self.u).max(0.0);
            factor *= self.u;
        }
        factor as f32
    }
}

/// The fall of a voice of `key` released now: `None` unless the sound's release is shaped and
/// its code is in the tables.
pub(super) fn fall_of(
    tables: &ShapedTables,
    model: &NpnoLevel,
    key: u8,
    sample_rate: f32,
) -> Option<ShapedFall> {
    let code = usize::from(model.shaped_release_code(key)?);
    (code < CODES).then(|| ShapedFall::new(tables, code, sample_rate))
}

impl PianoLayer {
    /// Reads the tables once, if an OS update file is named. Setup-time call (reads the file), so
    /// that a later switch on the audio thread finds them; changes no sound by itself.
    pub fn preload_shaped_release(&mut self) {
        if !self.shaped_tables_tried {
            self.shaped_tables = from_env().ok().flatten();
            self.shaped_tables_tried = true;
        }
    }

    /// Whether the loaded sound takes the shaped release: a Clavinet under
    /// `firmware_clav_release` (D1862), every other shaped sound under
    /// `firmware_shaped_release`, so that each opt-out covers its own sounds.
    pub(super) fn shaped_release_applies(&self) -> bool {
        let clavinet = self
            .sound
            .as_ref()
            .and_then(|s| s.firmware_level.as_ref())
            .is_some_and(|m| m.class() == CLASS_CLAVINET);
        if clavinet {
            self.firmware_clav_release
        } else {
            self.firmware_shaped_release
        }
    }

    /// Switches the firmware shaped release of Clavinet sounds. Reads the file as
    /// [`Self::set_firmware_shaped_release`] does.
    pub fn set_firmware_clav_release(&mut self, on: bool) {
        if on {
            self.preload_shaped_release();
        }
        self.firmware_clav_release = on;
    }

    /// Switches the firmware shaped release. Without an OS update file the engine keeps its own
    /// release (D22). Reads the file only if no load was tried yet, so a missing file is not
    /// looked for again from the audio thread.
    pub fn set_firmware_shaped_release(&mut self, on: bool) {
        if on {
            self.preload_shaped_release();
        }
        self.firmware_shaped_release = on;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::npno_level::{set_facts, test_image};
    use super::super::NpnoSound;
    use super::*;

    /// Synthetic tables: `F14 = 1.01`, `F12 = -0.0101` for code 20, identity elsewhere.
    fn tables() -> Arc<ShapedTables> {
        let mut a = [1 << 23; CODES];
        let mut b = [0; CODES];
        a[20] = (1.01 * Q23) as u32;
        b[20] = (0.0101 * Q23) as u32;
        Arc::new(ShapedTables { a, b })
    }

    fn layer(release_type: u8, code: u8) -> PianoLayer {
        let mut image = test_image(60, &[(0, 0, 0)], 0);
        set_facts(&mut image, 0x0464, 0, release_type);
        image[0x238 + 60] = code;
        let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 96_000], 48_000.0);
        sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(Arc::new(sound)));
        piano.shaped_tables = Some(tables());
        piano.shaped_tables_tried = true;
        piano.set_firmware_shaped_release(true);
        piano
    }

    fn env_after(piano: &mut PianoLayer, samples: usize) -> f32 {
        piano.note_on(60, 100);
        piano.note_off(60);
        for _ in 0..samples {
            piano.render_frame();
        }
        piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample)
            .map_or(0.0, |v| v.env)
    }

    /// `prod(u_k)` with `u' = F12 + F14 u` from 1.
    fn expected(samples: usize) -> f64 {
        let updates = (samples as f64 * crate::organ::FIRMWARE_FRAME_RATE_HZ / 96_000.0) as usize;
        let (a, b) = (
            f64::from((1.01 * Q23) as u32) / Q23,
            f64::from((0.0101 * Q23) as u32) / Q23,
        );
        let mut u = 1.0;
        (0..updates).fold(1.0, |gain, _| {
            u = (a * u - b).max(0.0);
            gain * u
        })
    }

    #[test]
    fn a_reserved_engine_has_looked_for_the_tables() {
        let mut engine = crate::engine::Stage4Engine::new(48_000.0);
        engine.reserve_audio_stages();
        assert!(engine.piano_a.shaped_tables_tried);
        assert!(engine.piano_b.shaped_tables_tried);
    }

    #[test]
    fn a_shaped_release_follows_the_recursion() {
        let env = env_after(&mut layer(2, 20), 480);
        assert!(
            (f64::from(env) - expected(480)).abs() < 2e-3,
            "{env} {}",
            expected(480)
        );
        let mut piano = layer(2, 20);
        assert!(env_after(&mut piano, 4800) < 1e-3, "it reaches silence");
    }

    #[test]
    fn other_sounds_and_codes_keep_the_engine_release() {
        let engine = (-0.01f32 / 0.080).exp();
        for (kind, code) in [(0, 20), (2, 60)] {
            let env = env_after(&mut layer(kind, code), 480);
            assert!((env - engine).abs() < 1e-3, "{kind} {code} {env}");
        }
        let mut off = layer(2, 20);
        off.set_firmware_shaped_release(false);
        assert!((env_after(&mut off, 480) - engine).abs() < 1e-3);
        // Under a half pedal the engine keeps its own time, with Soft Release off or on.
        for soft in [false, true] {
            let mut half = layer(2, 20);
            half.damper_half = true;
            half.soft_release = soft;
            let env = env_after(&mut half, 480);
            assert!(
                (env - (-0.01f32 / 0.180).exp()).abs() < 1e-3,
                "soft {soft}: {env}"
            );
        }
    }

    /// Both switches: under a half pedal the half pedal law applies, and the shaped fall starts
    /// at the lift from the level reached.
    #[test]
    fn the_half_pedal_law_comes_before_the_shaped_fall() {
        let mut piano = layer(2, 20);
        piano.firmware_half_pedal = true;
        piano.damper_half = true;
        let held = env_after(&mut piano, 48);
        let tau = 0.044 * 2.0f32.powf((20.0 - 46.0) / 6.0);
        assert!((held - (-0.001 / tau).exp()).abs() < 1e-3, "{held}");
        piano.damper_half = false;
        for _ in 0..480 {
            piano.render_frame();
        }
        let env = piano
            .voices
            .iter()
            .find(|v| v.active && !v.is_release_sample)
            .map_or(0.0, |v| v.env);
        let want = f64::from(held) * expected(480);
        assert!((f64::from(env) - want).abs() < 2e-3, "{env} {want}");
    }

    #[test]
    fn switching_reaches_a_voice_that_is_already_releasing() {
        let env = |piano: &PianoLayer| {
            piano
                .voices
                .iter()
                .find(|v| v.active && !v.is_release_sample)
                .map_or(0.0, |v| v.env)
        };
        let run = |piano: &mut PianoLayer| {
            for _ in 0..480 {
                piano.render_frame();
            }
        };
        let step = (-0.01f32 / 0.080).exp();
        // Off during the fall: the voice goes on with the engine's time.
        let mut off = layer(2, 20);
        let before = env_after(&mut off, 240);
        off.set_firmware_shaped_release(false);
        run(&mut off);
        assert!((env(&off) - before * step).abs() < 1e-3, "{}", env(&off));
        // On during an engine release: the fall starts there.
        let mut on = layer(2, 20);
        on.set_firmware_shaped_release(false);
        let before = env_after(&mut on, 240);
        on.set_firmware_shaped_release(true);
        run(&mut on);
        let want = f64::from(before) * expected(480);
        assert!((f64::from(env(&on)) - want).abs() < 2e-3, "{}", env(&on));
    }

    #[test]
    fn each_opt_out_covers_its_own_sounds() {
        // (class, legacy Clavinet, legacy shaped, takes the shaped release)
        for (class, no_clav, no_shaped, want) in [
            (4u8, false, false, true),
            (4, true, false, false),
            (4, false, true, true),
            (15, false, false, true),
            (15, false, true, false),
            (15, true, false, true),
        ] {
            let mut image = test_image(60, &[(0, 0, 0)], 0);
            set_facts(&mut image, 0x0464, 0, 2);
            image[0x44] = class;
            image[0x238 + 60] = 20;
            let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 96_000], 48_000.0);
            sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
            let mut piano = PianoLayer::new(48_000.0);
            piano.set_sound(Some(Arc::new(sound)));
            piano.shaped_tables = Some(tables());
            piano.shaped_tables_tried = true;
            if no_clav {
                piano.set_firmware_clav_release(false);
            }
            if no_shaped {
                piano.set_firmware_shaped_release(false);
            }
            assert_eq!(piano.shaped_release_applies(), want, "class {class}");
            // an engine release of 80 ms leaves 0.94 after 240 samples, the table falls further
            let fell = env_after(&mut piano, 240) > 0.0
                && piano.voices.iter().any(|v| v.shaped.flatten().is_some());
            assert_eq!(fell, want, "class {class} {no_clav} {no_shaped}");
        }
    }

    #[test]
    fn a_preload_is_the_only_read() {
        let mut piano = PianoLayer::new(48_000.0);
        piano.preload_shaped_release();
        assert!(piano.shaped_tables_tried);
        // Tables installed after it stay: the switch does not read again.
        piano.shaped_tables = Some(tables());
        piano.set_firmware_shaped_release(true);
        assert!(piano.shaped_tables.is_some());
    }

    #[test]
    fn a_fallen_voice_is_freed() {
        let mut piano = layer(2, 20);
        env_after(&mut piano, 4800);
        assert!(piano
            .voices
            .iter()
            .all(|v| !v.active || v.is_release_sample));
    }

    #[test]
    fn a_foreign_image_is_rejected() {
        assert!(ShapedTables::from_code(&vec![0; 0x30_0000]).is_err());
        assert!(ShapedTables::from_code(&[]).is_err());
    }

    /// Runs only with an OS update file (`NS4_WAVE_TABLES`, local, never committed): the tables
    /// are found, and every entry makes a fall that only shortens as the code falls.
    #[test]
    fn the_os_file_gives_the_tables() {
        let Ok(path) = std::env::var(WAVE_TABLES_ENV) else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let t = ShapedTables::from_file(path.as_ref()).expect("known OS");
        assert!((0..CODES).all(|i| t.a[i] > 1 << 23 && t.b[i] > t.a[i] - (1 << 23)));
        assert!((1..CODES).all(|i| t.b[i] < t.b[i - 1]));
    }

    /// `F14` and `F12` the ARM wrote at key-up for the per-key codes of EP1, Wurlitzer 1 and
    /// Clavinet D6 (`tools/arm_piano_shaped_release.py`) are `A[code] / 2^23` and
    /// `-B[code] / 2^23`: the hash is FNV-1a 64 of `A[code]`, `B[code]` for the codes below (a
    /// check value, not firmware content). Runs only with an OS update file (`NS4_WAVE_TABLES`).
    #[test]
    fn table_entries_equal_the_arm_words() {
        let Ok(path) = std::env::var(WAVE_TABLES_ENV) else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let t = ShapedTables::from_file(path.as_ref()).expect("known OS");
        let words: Vec<u8> = [13, 19, 20, 23, 28]
            .into_iter()
            .flat_map(|c| [t.a[c], t.b[c]])
            .flat_map(u32::to_le_bytes)
            .collect();
        assert_eq!(fnv1a64(&words), 0x223c_b8b5_69c0_36cf);
    }

    /// Both OS versions hold the checked bytes at their offset, once. Skips a version whose update
    /// file is not named.
    #[test]
    fn both_os_images_hold_the_block_at_its_offset() {
        crate::fw_image_v166::assert_block_in_both_versions(
            TABLE_AT,
            TABLE_BYTES,
            TABLE_FNV,
            fnv1a64,
        );
    }
}
