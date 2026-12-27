//! Output gain of the Ladder24 stage against resonance (part of the opt-in `--synth-filter-drive`,
//! `docs/research/synth-ladder-makeup.md`), read from the user's OS update file
//! (`NS4_WAVE_TABLES`) at setup time: firmware data, never in the repository (D128).
//!
//! VERIFIED (run, LLE, OS v1.66): the stage `0x12549D` stores a gain in `DM(0xC2954)` (pc
//! `0x125556`), and it equals the 129 word table at `DM(0xB0E11)` of the PNO core 2 image, read at
//! the resonance position with linear interpolation (ten resonance settings within 0.002, test
//! `the_gain_equals_the_stored_word_of_ten_lle_settings`; the run stores it on ORG core 2). The
//! drive stage multiplies it into its output. Without the file the gain is 1.

use std::path::Path;
use std::sync::Arc;

use crate::dsp_image::{self, cache::ImageCache, ldr};
use crate::engine::Stage4Engine;

/// Words of the table: positions 0..=128.
const WORDS: usize = 129;
/// DM word address of the table.
const BASE: u32 = 0xB0E11;
/// `ldr::core_sram` index of the second PNO core, where the voice stages run.
const PNO_CORE2: usize = 1;

/// The gain per resonance position.
#[derive(Debug, Clone, PartialEq)]
pub struct LadderMakeup([f32; WORDS]);

impl LadderMakeup {
    /// Reads the table from a flat SRAM image. Fails when the layout does not match: the table
    /// starts at exactly 1, every entry is a gain between 0.5 and 4, and the last word all but
    /// repeats the one before it (the curve ends flat).
    fn from_sram(sram: &[u8]) -> Result<Self, String> {
        let mut t = [0.0_f32; WORDS];
        for (i, v) in t.iter_mut().enumerate() {
            *v = f32::from_bits(ldr::dm_word(sram, BASE + i as u32));
        }
        let plain = t[0] == 1.0 && t.iter().all(|v| (0.5..=4.0).contains(v));
        if !plain || (t[WORDS - 1] - t[WORDS - 2]).abs() > 1e-3 {
            return Err("Ladder24 gain table not found".into());
        }
        Ok(Self(t))
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        let at = |e: String| format!("{}: {e}", path.display());
        let (code, os_ver) = dsp_image::bank0_code_and_version(path)?;
        let pno = dsp_image::image_of(&code, dsp_image::PNO).map_err(at)?;
        dsp_image::check_pno_support("Filter Drive", os_ver, pno).map_err(|e| at(e.to_string()))?;
        Self::from_sram(&ldr::core_sram(pno, PNO_CORE2).map_err(at)?).map_err(at)
    }

    /// The gain at a resonance position `0..128` (the chip's is `128 knob / 127`).
    pub fn gain(&self, position: f32) -> f32 {
        let p = if position.is_finite() {
            position.clamp(0.0, 127.999)
        } else {
            0.0
        };
        let i = p as usize;
        self.0[i] + (self.0[i + 1] - self.0[i]) * (p - i as f32)
    }
}

static CACHE: ImageCache<LadderMakeup> = ImageCache::new();

/// The table of the file `env` names (the `NS4_WAVE_TABLES` text): `Ok(None)` when it names none,
/// an error when the file cannot be used. Read once per path. Setup time only.
pub(crate) fn load(env: Option<&str>) -> Result<Option<Arc<LadderMakeup>>, String> {
    CACHE.get(env, LadderMakeup::from_file)
}

/// Hands the table to the three synth layers, which use it only under `fw_filter_drive`. Setup
/// time only; without a usable file the gain stays 1.
pub(crate) fn attach(engine: &mut Stage4Engine, env: Option<&str>) {
    let Ok(Some(table)) = load(env) else {
        return;
    };
    for layer in [
        &mut engine.synth_a,
        &mut engine.synth_b,
        &mut engine.synth_c,
    ] {
        layer.ladder_makeup = Some(table.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{SynthChain, SynthLayer};
    use crate::synth_types::FilterModel;

    /// Flat SRAM image with a made-up table: 1 at position 0, rising by 1/128 per word, the last
    /// word repeated.
    fn sram() -> Vec<u8> {
        let mut m = vec![0u8; ldr::SRAM_BYTES];
        for i in 0..WORDS as u32 {
            let w = (1.0 + i.min(127) as f32 / 128.0).to_bits();
            let at = 4 * (BASE + i) as usize;
            m[at..at + 4].copy_from_slice(&w.to_le_bytes());
        }
        m
    }

    #[test]
    fn the_gain_interpolates_between_words_and_stays_in_the_table() {
        let t = LadderMakeup::from_sram(&sram()).unwrap();
        assert_eq!(t.gain(0.0), 1.0);
        assert_eq!(t.gain(64.0), 1.5);
        assert_eq!(t.gain(64.5), 1.5 + 0.5 / 128.0);
        assert_eq!(t.gain(f32::NAN), 1.0);
        assert_eq!(t.gain(1e9), 1.0 + 127.0 / 128.0);
    }

    #[test]
    fn another_layout_is_refused() {
        assert!(LadderMakeup::from_sram(&vec![0u8; ldr::SRAM_BYTES]).is_err());
        let mut tail = sram();
        let at = 4 * (BASE + WORDS as u32 - 1) as usize;
        tail[at..at + 4].copy_from_slice(&2.0_f32.to_bits().to_le_bytes());
        assert!(LadderMakeup::from_sram(&tail).is_err());
    }

    #[test]
    fn a_driven_ladder_layer_takes_the_gain_of_its_resonance() {
        // A soft key keeps the saturator linear, so the table changes the level by its own gain.
        let step = |model, table: bool| {
            let mut s = SynthLayer::new(48_000.0);
            s.chain = SynthChain::FirmwareStrip;
            s.filter_model = model;
            s.resonance = 0.5;
            s.fw_filter_drive = true;
            s.amp_velocity = 1.0;
            if table {
                s.ladder_makeup = Some(Arc::new(LadderMakeup::from_sram(&sram()).unwrap()));
            }
            s.note_on(36, 1);
            let y: Vec<f32> = (0..9_600).map(|_| s.render_frame()[0]).collect();
            (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32).sqrt()
        };
        let ladder = step(FilterModel::Ladder24, true) / step(FilterModel::Ladder24, false);
        assert!((ladder - 1.5).abs() < 0.01, "{ladder}");
        assert_eq!(
            step(FilterModel::Lp24, true),
            step(FilterModel::Lp24, false)
        );
    }

    #[test]
    fn a_resonance_edit_on_a_held_note_follows_the_pass_smoother() {
        let layer = |table: bool| {
            let mut s = SynthLayer::new(48_000.0);
            s.chain = SynthChain::FirmwareStrip;
            s.filter_model = FilterModel::Ladder24;
            s.resonance = 0.0;
            s.fw_filter_drive = true;
            s.fw_resonance = true;
            s.fw_res_smooth = true;
            if table {
                s.ladder_makeup = Some(Arc::new(LadderMakeup::from_sram(&sram()).unwrap()));
            }
            s.note_on(36, 100);
            s
        };
        let (mut with, mut without) = (layer(true), layer(false));
        // the gain is the ratio of the two renders, which share every other stage
        let mut gain = |frames: usize| {
            let (mut a, mut b) = (0.0_f32, 0.0_f32);
            for _ in 0..frames {
                a += with.render_frame()[0].abs();
                b += without.render_frame()[0].abs();
            }
            a / b
        };
        for _ in 0..50 {
            gain(96);
        }
        assert!((gain(96) - 1.0).abs() < 1e-3);
        with.resonance = 0.5;
        without.resonance = 0.5;
        let mut gain = |frames: usize| {
            let (mut a, mut b) = (0.0_f32, 0.0_f32);
            for _ in 0..frames {
                a += with.render_frame()[0].abs();
                b += without.render_frame()[0].abs();
            }
            a / b
        };
        let first = gain(8);
        assert!(first < 1.1, "no step: {first}");
        for _ in 0..200 {
            gain(96);
        }
        assert!((gain(96) - 1.5).abs() < 0.01);
    }

    #[test]
    fn without_a_file_the_layers_keep_no_table() {
        assert_eq!(load(None), Ok(None));
        let mut engine = Stage4Engine::new(48_000.0);
        attach(&mut engine, None);
        assert!(engine.synth_a.ladder_makeup.is_none());
    }

    #[test]
    fn the_update_file_has_the_table() {
        // Needs the OS update file, like the other file-gated tests here.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let t = load(Some(&path)).unwrap().unwrap();
        assert!(t.gain(64.0) > 1.0);
    }

    #[test]
    fn the_image_table_is_the_one_the_stage_points_at() {
        use crate::synth::tests_fw_image_words::{core2, has_line, listing, PNO_IMAGE};
        let Some(pno) = core2(PNO_IMAGE) else {
            return;
        };
        // The Ladder24 stage takes the table pointer from `DM(0xC1361)`, stores the gain at its
        // pc `0x125556` and the drive stage reads `DM(0xC2954)`.
        assert_eq!(ldr::dm_word(&pno, 0xC1361), BASE);
        let stage = listing(&pno, 0x24A93A, 0x24AAB8);
        assert!(has_line(&stage, 0x24A992, "I7 = DM(0xc1361)"), "{stage}");
        assert!(
            stage.contains(&format!("{:#x} ", 2 * 0x12_5556)) && stage.contains("DM(18, I3) = R11"),
            "{stage}"
        );
        let drive = listing(&pno, 0x24FA00, 0x24FA66);
        assert!(has_line(&drive, 0x24FA04, "R8 = DM(0xc2954)"), "{drive}");
        let t = LadderMakeup::from_sram(&pno).unwrap();
        assert_eq!(t.gain(0.0), 1.0);
        assert!(t.gain(64.0) > 1.8);
    }
    #[test]
    fn the_table_of_the_image_is_found_and_starts_at_one() {
        use crate::dsp_image::synth_words as fw;
        fw::with_core(fw::PNO_CORE2, |m| {
            let bytes: Vec<u8> = (0..BASE + WORDS as u32)
                .flat_map(|a| m.dm(a).to_le_bytes())
                .collect();
            let t = LadderMakeup::from_sram(&bytes).expect("table at DM(0xB0E11)");
            assert_eq!((t.gain(0.0), t.gain(127.0)), (1.0, m.dmf(0xB0E11 + 127)));
        });
    }

    /// `DM(0xC2954)` of ORG core 2 in an LLE run (`lle_engine_run`, 80s Sci-Fi, a held note, common
    /// word 7 written by `--dsp-message`) against the table of the image at position `128 k / 127`.
    #[test]
    fn the_gain_equals_the_stored_word_of_ten_lle_settings() {
        use crate::dsp_image::synth_words as fw;
        fw::with_core(fw::PNO_CORE2, |m| {
            let bytes: Vec<u8> = (0..BASE + WORDS as u32)
                .flat_map(|a| m.dm(a).to_le_bytes())
                .collect();
            let t = LadderMakeup::from_sram(&bytes).expect("table");
            for (knob, stored) in [
                (0, 1.00001),
                (8, 1.16037),
                (16, 1.29699),
                (32, 1.46545),
                (48, 1.56361),
                (64, 1.84205),
                (80, 1.98662),
                (96, 1.84341),
                (112, 1.44254),
                (127, 1.25892),
            ] {
                let got = t.gain(128.0 * knob as f32 / 127.0);
                assert!((got - stored).abs() < 0.002, "knob {knob}: {got} {stored}");
            }
        });
    }
}
