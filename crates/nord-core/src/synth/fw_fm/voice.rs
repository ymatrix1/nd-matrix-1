//! Opt-in FM voice: pitch words, P words and the band table of a strip type 49..53 wired to the
//! stages [`fm_stage1`] / [`fm_stage2`].
//!
//! Spec `docs/specs/synth-engine.md` section 4.5, evidence `docs/research/fm-banks-1-2.md` s5.
//! One call renders four samples at the stage rate `2 * F_SY = 86804.6875 Hz` (`STAGE_RATE`;
//! both lanes, lane 0 is the x output). Nothing here is reachable from the default render path (D22).
//!
//! What is wired (all from committed numbers):
//!
//! | Stage input | Source | Status |
//! |---|---|---|
//! | `ratio`, `weights`, `gain` | P words `P[-32..-29]`, `P[-16..-9]`, `P[16..17]` of the type (`p_words.rs`) | VERIFIED (run) |
//! | `arm[12]` | ARM words `DM(0xC1599 ..)` = `P[-257 ..= -246]` of the type (`synth-p-words.csv`); `arm[0]` is the wave's ratio (`generator::scale`, set by [`FmVoice::select`]) | VERIFIED (run, `fm-banks-1-2.md` s11) |
//! | `p0` | `f / F_SY`, `f = 440 2^((midi - 69) / 12)` (0.0060277 at MIDI 60) | VERIFIED (note term `DM(0xC2716) = 0` gives 0.006028, run) |
//! | `pos` (W) | `semi 2^24` clipped to `+-0x58000000` (`DM(0xC1478)`), `semi = midi - 60` (zero at MIDI 60; the DSP writes `DM(0xC2716) = (midi - 60) 2^24` from the controller word, run) | VERIFIED (clip, image word, and `2^24` per semitone via `W_PER_SEMITONE`, `tools/verify_synth_fm_stages.py` and `the_frame_rate_and_the_position_word_scale_are_in_the_image`) |
//! | `x` | `DM(-5, I2)` = `DM(0xC1F91)` (the live Osc Ctrl word `s5`, see [`FmProgram::inputs_at`]); `P[-5]` is never written for types 49..53 (`data/synth-p-words.csv`, `tools/verify_synth_fm_stages.py`) and a fresh LLE boot reads `0` there | ASSUMED standalone default (`X_DEFAULT` = `0.2`, see the constant's doc) |
//! | band table | `fm_table_for(type, a4, a8)` of the wave (`generator.rs`, bit exact); `FmVoice::select(bank, category, wave)` | VERIFIED (run, 30 of 30 variants) |
//!
//! Checks of the rows: `the_stage_inputs_are_the_captured_p_word_rows`,
//! `select_writes_the_wave_ratio_into_the_first_arm_word`,
//! `pitch_term_of_midi_60_matches_the_captured_0_006028`,
//! `position_word_is_zero_at_midi_60_and_one_semitone_is_2_pow_24` and
//! `captured_cases_match_within_one_ulp`.

use super::generator::{fm_table_for, partial_words, scale};
use super::{fm_stage1, fm_stage2, fm_table, FmInputs, FmState, FmTable};
use crate::synth::p_words::{words_of_type, PWords};

/// VERIFIED: SY frame rate `44,444,000 / 1024` (ARM literal `0x47298A58`, `organ/lane_mix.rs`), checked by
/// `the_frame_rate_and_the_position_word_scale_are_in_the_image`.
pub const F_SY: f64 = 43_402.343_75;
/// ASSUMED, corrected address (2026-12-20, `docs/research/lle-synth-fm-wavetable-gaps.md` s3.1):
/// D305 probed `DM(0xC1695)` (`P[-5]`), which is always `0.0` for types 49..53. Disassembly of
/// `0x124269` at `0x2485d2` reads `R4 = DM(-5, I2)`, where `I2 = 0xC1F96` (`DM(I2-31) = 0xC1F77`
/// pos, `DM(I2-29) = 0xC1F79` p0), so `DM(-5, I2)` is `DM(0xC1F91)` (the live Osc Ctrl word). On
/// `Synth Clarinet` (`FM-H`, cat 0, wave 2), `pno2` reads `DM(0xC1F91) = 0x3e0f74b0` (`0.1401`,
/// peak `0.4975`) while `DM(0xC1695) = 0.0`. `X_DEFAULT` stays `0.2` for standalone callers until
/// the live ARM/DSP writer of `DM(0xC1F91)` is traced (defaults unchanged).
pub const X_DEFAULT: f32 = 0.2;
/// VERIFIED (pitch stage listing `0x24C4FC`): one semitone in the position word: the table index is
/// the field from bit 23 and one entry is 1/24 octave, checked by
/// `the_frame_rate_and_the_position_word_scale_are_in_the_image`.
pub const W_PER_SEMITONE: f64 = 16_777_216.0;
/// VERIFIED (`docs/research/synth-stage-equations.md` s pitch sum, `DM(0xC1478)`): clip of the pitch sum, checked
/// by `the_frame_rate_and_the_position_word_scale_are_in_the_image`.
pub const W_CLIP: i64 = 0x5800_0000;
/// Lowest ARM word index `P[-257]` of the `DM(I1-29 ..)` block.
const ARM_FIRST: i32 = -257;
const FIRST_FM_TYPE: u8 = 49;
const LAST_FM_TYPE: u8 = 53;

/// Position word `W` of a note (`semi` semitones above MIDI 60): `semi 2^24` clipped to `+-0x58000000`.
pub fn position_word(semi: f32) -> u32 {
    let v = (f64::from(semi) * W_PER_SEMITONE).round() as i64;
    v.clamp(-W_CLIP, W_CLIP) as i32 as u32
}

/// Pitch term `p0 = f / F_SY` of a (fractional) MIDI note.
pub fn pitch_term(midi: f32) -> f32 {
    let f = 440.0 * ((f64::from(midi) - 69.0) / 12.0).exp2();
    (f / F_SY) as f32
}

/// The fractional MIDI note of a frequency (inverse of `440 * 2^((midi - 69) / 12)`), so
/// `SynthLayer`'s per-sample `eff_freq` (octave shift, pitch cents, glide, vibrato, bend already
/// folded in) can drive `FmVoice::set_note` every frame instead of once at note-on.
pub fn midi_of_freq(freq_hz: f32) -> f32 {
    (69.0 + 12.0 * (f64::from(freq_hz.max(1e-6)) / 440.0).log2()) as f32
}

/// Static stage inputs of strip type `ty` (49..=53) from its P words; `None` without capture.
pub fn inputs_for(ty: u8) -> Option<FmInputs> {
    let p: &PWords = words_of_type(usize::from(ty))?;
    fm_table(ty)?;
    let g = |i: i32| p.get(i).unwrap_or(0.0);
    Some(FmInputs {
        p0: [0.0; 2],
        ratio: [[g(-32), g(-31)], [g(-30), g(-29)]],
        inc_scale: 31,
        pos: [0; 2],
        x: [X_DEFAULT; 2],
        arm: std::array::from_fn(|k| g(ARM_FIRST + k as i32)),
        weights: std::array::from_fn(|k| g(-16 + k as i32)),
        gain: [g(16), g(17)],
    })
}

/// The layer-constant part of an FM voice selection (type, P words, ARM words, band table): the
/// same for every polyphonic voice of a layer, so `SynthLayer` holds one `FmProgram`, not one per
/// voice (TD-05: the 361-word table alone is 1,444 B; 16 voices would blow the per-voice budget).
/// Per-voice state (phase accumulators, the resampler ring) is [`super::FmVoiceStream`].
#[derive(Debug, Clone, Copy)]
pub struct FmProgram {
    /// The selection `(bank, category, wave)` this program was built from (Store reads it back).
    pub(crate) selection: (u8, u8, u8),
    pub(crate) ty: u8,
    pub(crate) inp: FmInputs,
    pub(crate) table: FmTable,
}

impl FmProgram {
    /// `(bank, category, wave)`: bank 1 `FM-H` / 2 `FM-I`, the arguments of [`Self::select`].
    pub fn selection(&self) -> (u8, u8, u8) {
        self.selection
    }

    /// The DSP's note-on words of this selection for voice record `voice`.
    pub fn note_phases(&self, voice: usize) -> super::phases::NotePhases {
        let (bank, _, wave) = self.selection;
        super::phases::note_phases(self.ty, bank, wave, voice)
    }

    /// The program of an FM oscillator selection, see [`FmVoice::select`].
    pub fn select(bank: u8, category: u8, wave: u8) -> Option<Self> {
        let v = FmVoice::select(bank, category, wave)?;
        Some(Self {
            selection: (bank, category, wave),
            ty: v.ty,
            inp: v.inp,
            table: v.table,
        })
    }

    /// This program's static inputs with the position word and pitch term of `midi` (fractional)
    /// and `depth` in place of the table's `x` (`DM(-5, I2)` = `DM(0xC1F91)`). VERIFIED (D1313a):
    /// `render.rs` feeds `fw_fm::depth::Depth::value()`, which implements the Osc Ctrl spread
    /// word `s5` (`tools/synth_osc_ctrl_law.py`; oracle readings in test
    /// `negative_amount_and_velocity_equal_the_oracle_readings`, LLE readings of `pno2:0xC1F91`
    /// in `the_law_reproduces_the_lle_readings` and `docs/research/fm-wave-lle-compare.md` s3).
    pub fn inputs_at(&self, midi: f32, depth: f32) -> FmInputs {
        let mut inp = self.inp;
        inp.pos = [position_word(midi - 60.0); 2];
        inp.p0 = [pitch_term(midi); 2];
        inp.x = [depth; 2];
        inp
    }
}

/// One FM voice: type, static words, phase state.
#[derive(Debug, Clone, Copy)]
pub struct FmVoice {
    ty: u8,
    inp: FmInputs,
    table: FmTable,
    /// Oscillator phases.
    pub state: FmState,
}

impl FmVoice {
    /// New voice of strip type `ty` (49..=53); `None` for other types.
    pub fn new(ty: u8) -> Option<Self> {
        Some(Self {
            ty,
            inp: inputs_for(ty)?,
            table: *fm_table(ty)?,
            state: FmState::default(),
        })
    }

    /// Voice of an FM oscillator selection: `bank` 1 (`FM-H`) or 2 (`FM-I`), `category` 0..=4 (strip
    /// type `49 + category`), `wave` the item of the bank (`partial_words`).
    pub fn select(bank: u8, category: u8, wave: u8) -> Option<Self> {
        let ty = FIRST_FM_TYPE
            .checked_add(category)
            .filter(|t| *t <= LAST_FM_TYPE)?;
        let (a4, a8) = partial_words(bank, wave)?;
        let mut v = Self::new(ty)?;
        v.table = fm_table_for(ty, a4, a8)?;
        // VERIFIED: the strip apply `0xC01CE7D8` writes the wave ratio `Sc` of the table
        // generator to `DM(0xC1599)` = `arm[0]` (test
        // `a_selected_wave_writes_the_ratio_word_of_the_arm_capture`). EMPIRICAL (recorded ARM and
        // LLE runs, no test): for all 5 x 86 waves it is within 2 ulp and apart from the table and
        // note phase words no other word changes (`docs/research/fm-banks-1-2.md` s11).
        v.inp.arm[0] = scale(a4, a8);
        Some(v)
    }

    /// Sets the note (`midi` may be fractional); W and `p0` follow the pitch stage.
    pub fn set_note(&mut self, midi: f32) {
        let w = position_word(midi - 60.0);
        self.inp.pos = [w; 2];
        self.inp.p0 = [pitch_term(midi); 2];
    }

    /// Four samples of both lanes (`out[k][lane]`). Types 49 and 53 run stage 1, 50..=52 stage 2.
    pub fn render4(&mut self) -> [[f32; 2]; 4] {
        match self.ty {
            49 | 53 => fm_stage1(&mut self.state, &self.inp, &self.table),
            _ => fm_stage2(&mut self.state, &self.inp, &self.table),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_of_freq_is_the_inverse_of_a440_and_survives_the_round_trip() {
        assert!((midi_of_freq(440.0) - 69.0).abs() < 1e-4);
        for midi in [21.0f32, 60.0, 72.0, 108.0] {
            let f = 440.0 * ((midi - 69.0) / 12.0).exp2();
            assert!((midi_of_freq(f) - midi).abs() < 1e-3, "midi {midi}");
        }
    }

    #[test]
    fn position_word_is_zero_at_midi_60_and_one_semitone_is_2_pow_24() {
        assert_eq!(position_word(0.0), 0);
        assert_eq!(position_word(1.0), 1 << 24);
        assert_eq!(position_word(-1.0), (-(1i32 << 24)) as u32);
        assert_eq!(position_word(1000.0), 0x5800_0000);
        assert_eq!(position_word(-1000.0), (-0x5800_0000i32) as u32);
    }

    #[test]
    fn pitch_term_of_midi_60_matches_the_captured_0_006028() {
        assert!((pitch_term(60.0) - 0.006_028).abs() < 2e-6);
        assert!((pitch_term(72.0) / pitch_term(60.0) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn inputs_carry_the_type_words_and_only_types_49_to_53_build() {
        for ty in 49..=53 {
            let inp = inputs_for(ty).expect("captured type");
            assert!(inp.gain[0] > 0.0, "type {ty} has P[16]");
            assert!(inp.arm.iter().any(|v| *v != 0.0));
        }
        assert!(FmVoice::new(48).is_none() && FmVoice::new(54).is_none());
    }

    #[test]
    fn voice_renders_finite_audio_and_advances_phase() {
        for ty in 49..=53 {
            let mut v = FmVoice::new(ty).unwrap();
            v.set_note(60.0);
            let a = v.render4();
            let b = v.render4();
            assert!(a.iter().chain(&b).flatten().all(|s| s.is_finite()));
            assert_ne!(a, b, "type {ty} phases advance");
        }
    }

    #[test]
    fn rendering_is_deterministic_and_note_dependent() {
        let run = |m: f32| {
            let mut v = FmVoice::new(49).unwrap();
            v.set_note(m);
            (0..8).flat_map(|_| v.render4()).collect::<Vec<_>>()
        };
        assert_eq!(run(60.0), run(60.0));
        assert_ne!(run(60.0), run(72.0));
    }

    #[test]
    fn select_builds_the_table_of_the_wave() {
        let h = FmVoice::select(1, 0, 8).expect("FM-H 8");
        let want = fm_table(49).unwrap();
        assert!(h.table.iter().zip(want).all(|(a, b)| a.abs_diff(*b) <= 1));
        let i = FmVoice::select(2, 2, 12).expect("FM-I 12");
        assert_ne!(i.table, h.table);
        assert!(FmVoice::select(1, 5, 0).is_none());
        assert!(FmVoice::select(1, 0, 25).is_none());
        assert!(FmVoice::select(3, 0, 0).is_none());
    }

    /// ARM strip apply `0xC01CE7D8`: `DM(0xC1599)` is the wave's ratio (`Sc`); the LLE reads 2.0
    /// on `Synth Clarinet` (`FM-H` wave 2) where the type default is 8.0.
    #[test]
    fn select_writes_the_wave_ratio_into_the_first_arm_word() {
        let arm0 = |bank, cat, wave| FmVoice::select(bank, cat, wave).unwrap().inp.arm[0];
        assert_eq!(arm0(1, 0, 0), 0.5);
        assert_eq!(arm0(1, 0, 2), 2.0);
        assert_eq!(arm0(1, 3, 16), 16.0);
        assert_eq!(arm0(1, 4, 24), 24.0);
        assert!((arm0(2, 0, 0) - 0.5).abs() < 1e-6);
        assert!((arm0(2, 1, 12) - 1.0).abs() < 1e-6);
        assert!((arm0(2, 2, 19) - 2f32.powf(7.0 / 12.0)).abs() < 1e-6);
        // The other ARM words stay those of the type.
        let v = FmVoice::select(1, 2, 12).unwrap();
        assert_eq!(v.inp.arm[1..], inputs_for(51).unwrap().arm[1..]);
    }

    #[test]
    fn partial_ratio_changes_the_audio() {
        let run = |wave: u8| {
            let mut v = FmVoice::select(1, 0, wave).unwrap();
            v.set_note(60.0);
            (0..16).flat_map(|_| v.render4()).collect::<Vec<_>>()
        };
        assert_ne!(run(2), run(9));
    }

    #[test]
    fn the_stage_inputs_are_the_captured_p_word_rows() {
        const CSV: &str = include_str!("../../../../../docs/research/data/synth-p-words.csv");
        for ty in FIRST_FM_TYPE..=LAST_FM_TYPE {
            let word = |p: i32| {
                let (ty, p) = (ty.to_string(), p.to_string());
                CSV.lines()
                    .map(|l| l.split(',').collect::<Vec<_>>())
                    .find(|f| f.len() > 5 && f[..3] == [&ty, "0", "0"] && f[4] == p)
                    .map_or(0, |f| {
                        u32::from_str_radix(f[5].trim_start_matches("0x"), 16).unwrap()
                    })
            };
            let inp = inputs_for(ty).expect("captured type");
            let bits = |i: i32, v: f32| assert_eq!(v.to_bits(), word(i), "type {ty} P[{i}]");
            for (k, v) in inp.ratio.iter().flatten().enumerate() {
                bits(-32 + k as i32, *v);
            }
            for (k, v) in inp.weights.iter().enumerate() {
                bits(-16 + k as i32, *v);
            }
            for (k, v) in inp.arm.iter().enumerate() {
                bits(-257 + k as i32, *v);
            }
            bits(16, inp.gain[0]);
            bits(17, inp.gain[1]);
        }
    }

    #[test]
    fn the_frame_rate_and_the_position_word_scale_are_in_the_image() {
        crate::synth::tests_image::for_each_image(|img| {
            assert!(img.arm_has((F_SY as f32).to_bits()));
            assert_eq!(i64::from(img.dm(0xC1478)), W_CLIP);
            // the index field starts at bit 23 (`len << 6 | pos`)
            let pos = img.dm(0xC147A) & 0x3F;
            assert_eq!(pos, 23);
            let table = img.dm(0xC1476);
            let entry = |i: u32| f64::from(f32::from_bits(img.dm(table + i)));
            for i in 0..24 {
                let step = entry(i + 1) / entry(i);
                assert!((step - 2f64.powf(1.0 / 24.0)).abs() < 5e-6, "{i}: {step}");
            }
            // two entries of 2^23 each make one semitone
            assert_eq!(W_PER_SEMITONE, f64::from(2u32 << pos));
        });
    }
    #[test]
    fn frame_rate_and_pitch_clip_equal_the_firmware_words() {
        use crate::dsp_image::synth_words as fw;
        // the ARM's sample-rate literal
        fw::with_code(|code| {
            let at = 0x1B_F74C;
            let word = u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
            assert_eq!(f64::from(f32::from_bits(word)), F_SY);
        });
        fw::with_core(fw::ORG_CORE2, |m| {
            assert_eq!(i64::from(m.dm(0xC1478)), W_CLIP);
        });
    }

    #[test]
    fn a_selected_wave_writes_the_ratio_word_of_the_arm_capture() {
        let csv = include_str!("../../../../../docs/research/data/synth-p-words.csv");
        for category in 0..5u8 {
            let row = format!("{},0,0,0xc1599,", 49 + category);
            let line = csv.lines().find(|l| l.starts_with(&row)).expect("row");
            let word = line.split(',').nth(5).unwrap().trim_start_matches("0x");
            // FM-H wave 8 is the default strip word `a8 = 0x80000` of the capture
            let v = FmVoice::select(1, category, 8).expect("FM-H 8");
            let want = u32::from_str_radix(word, 16).unwrap();
            assert_eq!(v.inp.arm[0].to_bits(), want, "category {category}");
        }
    }
    /// `P[index]` of a strip type under Unison 0 in the ARM capture.
    fn p_word(ty: u8, index: i32) -> Option<u32> {
        let csv = include_str!("../../../../../docs/research/data/synth-p-words.csv");
        let head = format!("{ty},0,0,");
        csv.lines()
            .filter(|l| l.starts_with(&head))
            .find(|l| l.split(',').nth(4).and_then(|p| p.parse().ok()) == Some(index))
            .and_then(|l| u32::from_str_radix(&l.split(',').nth(5)?[2..], 16).ok())
    }

    #[test]
    fn stage_inputs_equal_the_words_of_the_arm_capture() {
        for ty in 49..=53u8 {
            let inp = inputs_for(ty).expect("captured type");
            let got = (inp.ratio.iter().flatten().enumerate())
                .map(|(k, v)| (-32 + k as i32, v))
                .chain(
                    inp.weights
                        .iter()
                        .enumerate()
                        .map(|(k, v)| (-16 + k as i32, v)),
                )
                .chain(inp.gain.iter().enumerate().map(|(k, v)| (16 + k as i32, v)))
                .chain(
                    inp.arm
                        .iter()
                        .enumerate()
                        .map(|(k, v)| (ARM_FIRST + k as i32, v)),
                );
            for (index, v) in got {
                let want = p_word(ty, index).unwrap_or(0);
                assert_eq!(v.to_bits(), want, "type {ty} P[{index}]");
            }
        }
    }

    /// The pitch table of the image: two entries a semitone, MIDI 60 at `DM(0xB069B)`.
    #[test]
    fn pitch_term_equals_the_pitch_table_of_the_image() {
        use crate::dsp_image::synth_words as fw;
        fw::with_core(fw::ORG_CORE2, |m| {
            for k in -24..=24i32 {
                let want = m.dmf((0xB069B + k) as u32);
                let got = pitch_term(60.0 + k as f32 / 2.0);
                assert!((got / want - 1.0).abs() < 2e-6, "{k}: {got} {want}");
            }
        });
    }
}
