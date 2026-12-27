//! Start phases of the word-fed unison voices (MULTI, SUPER) under `--synth-stage-unison`, read
//! from the user's OS update file (`NS4_WAVE_TABLES`) at setup time: firmware data, never in the
//! repository (D128).
//!
//! VERIFIED (run, LLE, OS v1.66, `docs/research/synth-stage-unison.md`): the PNO core 2 image
//! initialises one table of phase words per synth voice channel `c` in `0..16`, at DM
//! `0xC2336 + 32 c`: sixteen words (lane x at even offsets, lane y one above, as
//! `tools/synth_wave_oracle.py` pokes them) and then sixteen zeros. The words of a channel are
//! unchanged up to its first note, and only the stage was seen to write them after that
//! (`lle_engine_run --probe` / `--wwatch`).
//!
//! ASSUMED: engine voice slot `c` of every layer starts from channel `c`, on every note. The
//! firmware channels are shared by the layers and keep running between notes.

use std::path::Path;
use std::sync::Arc;

use super::FwStageState;
use crate::dsp_image::{self, cache::ImageCache, ldr};
use crate::engine::Stage4Engine;

/// Synth voice channels with a table of their own.
pub const CHANNELS: usize = 16;
/// DM word address of channel 0's table.
const BASE: u32 = 0xC2336;
/// Words from one channel's table to the next.
const STRIDE: u32 = 32;
/// Phase words of a channel: eight voices, two lanes.
const WORDS: usize = 16;
/// `ldr::core_sram` index of the second PNO core, where the voice stages run.
const PNO_CORE2: usize = 1;

/// DM word address of channel 0's stage frame phases (the single-oscillator stages).
const LANE_BASE: u32 = 0xC1F81;
/// Words from one channel's stage frame to the next.
const LANE_STRIDE: u32 = 0x36;
/// Phase words of the lanes a single-oscillator stage plays: `[2 oscillator + lane]`.
const LANE_WORDS: usize = 4;

/// Per channel start phases of the single-oscillator stage lanes, as the image holds them.
type Lanes = [[u32; LANE_WORDS]; CHANNELS];

/// The phase words of every voice channel: the MULTI / SUPER tables, and the lanes of the
/// single-oscillator stages (`None` when the image does not have their layout).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartPhases([[u32; WORDS]; CHANNELS], Option<Lanes>);

/// VERIFIED (run, LLE, OS v1.66, `docs/research/synth-lane-phases.md`): the frame of channel `c`
/// holds its lane phases at `0xC1F81 + 0x36 c`; channel 0 is all zeros and channel `c` is `c`
/// times channel 1. An image without that shape is refused.
/// Checked by `lane_phase_frames_start_at_the_cited_word` (image words) and
/// `tests::lane_phases_need_the_multiple_of_channel_one` (the refusal).
fn lanes_from_sram(sram: &[u8]) -> Option<Lanes> {
    let lanes: Lanes = std::array::from_fn(|c| {
        std::array::from_fn(|i| ldr::dm_word(sram, LANE_BASE + LANE_STRIDE * c as u32 + i as u32))
    });
    let shaped = lanes.iter().enumerate().all(|(c, words)| {
        words
            .iter()
            .zip(&lanes[1])
            .all(|(&w, &unit)| w == unit.wrapping_mul(c as u32))
    });
    (shaped && lanes[1].iter().all(|&w| w != 0)).then_some(lanes)
}

impl StartPhases {
    /// Reads the tables from a flat SRAM image. Fails when the layout does not match: a table of
    /// zeros only, or a word set in the sixteen that follow it.
    fn from_sram(sram: &[u8]) -> Result<Self, String> {
        let mut tables = [[0u32; WORDS]; CHANNELS];
        for (c, table) in tables.iter_mut().enumerate() {
            let at = BASE + STRIDE * c as u32;
            for (i, w) in table.iter_mut().enumerate() {
                *w = ldr::dm_word(sram, at + i as u32);
            }
            let spare_clear = (WORDS as u32..STRIDE).all(|i| ldr::dm_word(sram, at + i) == 0);
            if !spare_clear || table.iter().all(|&w| w == 0) {
                return Err(format!("voice phase table of channel {c} not found"));
            }
        }
        Ok(Self(tables, lanes_from_sram(sram)))
    }

    /// Lane phases in cycles that voice channel `channel` holds before its first note.
    pub(super) fn lanes(&self, channel: usize) -> Option<[f32; LANE_WORDS]> {
        // 24 bits are exact in an `f32` and never round up to a whole cycle.
        self.1
            .map(|l| l[channel % CHANNELS].map(|w| (w >> 8) as f32 / 16_777_216.0))
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        let at = |e: String| format!("{}: {e}", path.display());
        let (code, os_ver) = dsp_image::bank0_code_and_version(path)?;
        let pno = dsp_image::image_of(&code, dsp_image::PNO).map_err(at)?;
        dsp_image::check_pno_support("Stage unison", os_ver, pno).map_err(|e| at(e.to_string()))?;
        Self::from_sram(&ldr::core_sram(pno, PNO_CORE2).map_err(at)?).map_err(at)
    }

    /// Fresh stage state of a note on voice slot `channel`.
    pub(super) fn state(&self, channel: usize) -> FwStageState {
        let words = &self.0[channel % CHANNELS];
        let mut s = FwStageState::default();
        // 24 bits are exact in an `f32` and never round up to a whole cycle.
        let cycles = |w: u32| (w >> 8) as f32 / 16_777_216.0;
        let (pairs, _) = words.as_chunks::<2>();
        for (j, pair) in pairs.iter().enumerate() {
            s.phases[j] = cycles(pair[0]);
            s.phases_y[j] = cycles(pair[1]);
        }
        for (j, pair) in pairs.iter().take(s.s24.phase.len()).enumerate() {
            s.s24.phase[j] = pair[0];
            s.s24.phase_y[j] = pair[1];
        }
        s
    }
}

static CACHE: ImageCache<StartPhases> = ImageCache::new();

/// The tables of the file `env` names (the `NS4_WAVE_TABLES` text): `Ok(None)` when it names none,
/// an error when the file cannot be used. Read once per path. Setup time only.
pub(crate) fn load(env: Option<&str>) -> Result<Option<Arc<StartPhases>>, String> {
    CACHE.get(env, StartPhases::from_file)
}

/// Reads the tables (once per file) and hands them to the three synth layers, which use them only
/// under `stage_unison`: a real-time host moves that switch with `apply_exact` on the audio thread,
/// which reads no file, so `Stage4Engine::reserve_audio_stages` calls this while the engine is
/// built. Setup time only; without a usable file the layers keep the ASSUMED spread of
/// `FwStageState::staggered`.
pub(crate) fn attach(engine: &mut Stage4Engine, env: Option<&str>) {
    let Ok(Some(phases)) = load(env) else {
        return;
    };
    for layer in [
        &mut engine.synth_a,
        &mut engine.synth_b,
        &mut engine.synth_c,
    ] {
        layer.stage_unison_phases = Some(phases.clone());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::synth::{PTable, StageWords, SynthLayer};

    /// Flat SRAM image with made-up words in the layout of the firmware tables.
    fn sram() -> Vec<u8> {
        let mut m = vec![0u8; ldr::SRAM_BYTES];
        for c in 0..CHANNELS as u32 {
            for i in 0..WORDS as u32 {
                let w = (c << 28) | (i << 20) | 0x100;
                let at = 4 * (BASE + STRIDE * c + i) as usize;
                m[at..at + 4].copy_from_slice(&w.to_le_bytes());
            }
        }
        m
    }

    /// Tables of made-up words, with the lane phases of `lanes_from_sram`'s layout.
    pub(crate) fn made_up() -> StartPhases {
        let mut m = sram();
        for c in 0..CHANNELS as u32 {
            for i in 0..LANE_WORDS as u32 {
                let w = ((i + 1) << 28).wrapping_mul(c);
                let at = 4 * (LANE_BASE + LANE_STRIDE * c + i) as usize;
                m[at..at + 4].copy_from_slice(&w.to_le_bytes());
            }
        }
        StartPhases::from_sram(&m).unwrap()
    }

    #[test]
    fn a_channel_takes_its_own_words_by_lane() {
        let p = StartPhases::from_sram(&sram()).unwrap();
        let s = p.state(1);
        assert_eq!(s.phases[2], p.0[1][4] as f32 / 4_294_967_296.0);
        assert_eq!(s.phases_y[2], p.0[1][5] as f32 / 4_294_967_296.0);
        assert_eq!((s.s24.phase[3], s.s24.phase_y[3]), (p.0[1][6], p.0[1][7]));
        assert_eq!(p.state(CHANNELS + 1).phases, s.phases);
        assert_ne!(p.state(0).phases, s.phases);
    }

    #[test]
    fn lane_phases_need_the_multiple_of_channel_one() {
        let mut m = sram();
        assert_eq!(StartPhases::from_sram(&m).unwrap().lanes(0), None);
        for c in 0..CHANNELS as u32 {
            for i in 0..LANE_WORDS as u32 {
                let w = ((i + 1) << 28).wrapping_mul(c);
                let at = 4 * (LANE_BASE + LANE_STRIDE * c + i) as usize;
                m[at..at + 4].copy_from_slice(&w.to_le_bytes());
            }
        }
        let p = StartPhases::from_sram(&m).unwrap();
        assert_eq!(p.lanes(0), Some([0.0; 4]));
        assert_eq!(p.lanes(1), Some([0.0625, 0.125, 0.1875, 0.25]));
        assert_eq!(p.lanes(CHANNELS + 2), Some([0.125, 0.25, 0.375, 0.5]));
        let at = 4 * (LANE_BASE + LANE_STRIDE * 3) as usize;
        m[at] = 1;
        assert_eq!(StartPhases::from_sram(&m).unwrap().lanes(0), None);
    }

    #[test]
    fn another_layout_is_refused() {
        let mut spare = sram();
        spare[4 * (BASE + STRIDE + WORDS as u32) as usize] = 1;
        assert!(StartPhases::from_sram(&spare)
            .unwrap_err()
            .contains("channel 1"));
        assert!(StartPhases::from_sram(&vec![0u8; ldr::SRAM_BYTES]).is_err());
    }

    #[test]
    fn a_note_uses_the_tables_only_under_the_switch() {
        let mut layer = SynthLayer::new(48_000.0);
        layer.stage_words = StageWords::for_wave(6, 0);
        layer.p_table = Some(PTable::FITTED);
        layer.stage_unison_phases = Some(Arc::new(StartPhases::from_sram(&sram()).unwrap()));
        assert_eq!(
            layer.new_stage_state(3).phases,
            FwStageState::staggered().phases
        );
        layer.stage_unison = true;
        let want = layer.stage_unison_phases.as_ref().unwrap().state(3).phases;
        assert_eq!(layer.new_stage_state(3).phases, want);
        layer.stage_words = None;
        assert_eq!(layer.new_stage_state(3).phases, [0.0; 8]);
    }

    #[test]
    fn without_a_file_the_layers_keep_no_tables() {
        assert_eq!(load(None), Ok(None));
        let mut engine = Stage4Engine::new(48_000.0);
        attach(&mut engine, None);
        assert!(engine.synth_a.stage_unison_phases.is_none());
    }

    #[test]
    fn the_update_file_has_a_table_per_channel() {
        // Needs the OS update file, like the other file-gated tests here.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let p = load(Some(&path)).unwrap().unwrap();
        for c in 1..CHANNELS {
            assert_ne!(p.0[c], p.0[0], "channel {c}");
        }
        assert_eq!(p.lanes(0), Some([0.0; 4]));
    }

    #[test]
    fn the_lane_words_start_at_the_lane_base() {
        // The word before the lane words is the same in every channel: a base one word off would
        // take it for a lane word, or lose the last lane.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let (code, _) = dsp_image::bank0_code_and_version(Path::new(&path)).unwrap();
        let pno = dsp_image::image_of(&code, dsp_image::PNO).unwrap();
        let sram = ldr::core_sram(pno, PNO_CORE2).unwrap();
        let word = |c: u32, i: u32| ldr::dm_word(&sram, LANE_BASE + LANE_STRIDE * c + i - 1);
        for c in 1..CHANNELS as u32 {
            assert_eq!(word(c, 0), word(0, 0), "channel {c}");
            assert_ne!(word(c, 1), word(0, 1), "channel {c}");
        }
    }
}
