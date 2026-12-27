//! Firmware Osc Ctrl of a voice: knob, LFO and oscillator envelope (default since D1314b,
//! `--synth-fw-osc-ctrl`, `SynthLayer::fw_osc_ctrl`, strip chain only).
//!
//! Spec: `docs/specs/synth-engine.md` section 4.9; evidence
//! `docs/research/synth-osc-ctrl-law.md`, checked by `tools/synth_osc_ctrl_law.py` (7 cases,
//! worst error 7.8e-6).
//!
//! ```text
//! s5  = clip(knob + (A/254) (wave + 1) + env, 0, 1)    stages reading `DM(-5, I2)`
//! mod = clip((A/127) wave + env, -1, 1)                Shape triangle and square (`s19`)
//! ```
//!
//! `knob` is `kOscCtrl / 127`, `A / 127` the LFO amount (only when the LFO points at Osc Ctrl),
//! `wave` the LFO value `-1..=1` and `env` the oscillator envelope term ([`env_term`], only when the
//! envelope points at Osc Ctrl).
//!
//! The sample player, the WAVE bank, the PURE waves, noise and MISC 0 / 1 never read either word,
//! so they keep ignoring Osc Ctrl.

use super::fw_stages::{square_wave_mod, FwStage, FwStageState, HostRate, HostRing};
use super::gain_dezip::SY_FRAME_RATE_HZ;
use super::StageWords;

/// VERIFIED: for the stages that read `s5` the LFO reaches the control word as `wave + 1`: the
/// ARM writes the offset word `DM(0xC13A9) = 1.0` with the destination Osc Ctrl
/// (`synth-lfo-arm-words.csv`, test `lfo_offset_and_depth_equal_the_arm_words`). EMPIRICAL
/// (recorded recall, no test): it writes 0 for the Shape triangle and square stages
/// (`docs/research/synth-osc-ctrl-law.md` s2).
const LFO_OFFSET: f32 = 1.0;

/// VERIFIED: the ARM's depth word for destination Osc Ctrl is `A / 254` (`synth-lfo-arm-words.csv`,
/// `lfo_offset_and_depth_equal_the_arm_words`).
/// EMPIRICAL (recorded recall of 20 factory programs, no test): the Shape triangle and square
/// stages get `A / 127` instead, twice as much (`docs/research/synth-osc-ctrl-law.md` s2).
const SPREAD_DEPTH_SCALE: f32 = 0.5;

/// Envelope term of both control words for the Osc Env Amount `a` (`Env Amt / 60`, `-1..=1`) and the
/// envelope level `L` (`0..=1`): `a L` for a positive amount and `|a| (1 - L)` for a negative one, so
/// a negative amount starts at `|a|` and closes as the envelope rises. Osc Env velocity scales the
/// whole term by `G / 128`.
///
/// VERIFIED: the ARM writes `-1.0` to strip word 24 (`DM 0xE0018`) at program recall, and with it the
/// ORG core 2 envelope chain `DM(0xC1192)` gives these values at both signs
/// (`tools/synth_osc_ctrl_law.py`, `docs/research/synth-osc-ctrl-law.md` s1.1).
#[inline]
pub(super) fn env_term(amount: f32, level: f32) -> f32 {
    amount * level + (-amount).max(0.0)
}

/// The two control words of one voice and sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CtrlWords {
    /// `s5`, `0..=1`: the Osc Ctrl of every stage that reads the spread word.
    pub spread: f32,
    /// `s19`, `-1..=1`: the modulation of the Shape triangle and square stages.
    pub shape_mod: f32,
}

/// The control words for the knob `0..=1`, the LFO amount `0..=1` (zero unless the LFO points at
/// Osc Ctrl), the LFO value `-1..=1` and the envelope term ([`env_term`], zero unless the envelope
/// points at Osc Ctrl).
#[inline]
pub(super) fn ctrl_words(knob: f32, lfo_amount: f32, lfo_val: f32, env: f32) -> CtrlWords {
    let spread_lfo = SPREAD_DEPTH_SCALE * lfo_amount * (lfo_val + LFO_OFFSET);
    CtrlWords {
        spread: (knob + spread_lfo + env).clamp(0.0, 1.0),
        shape_mod: (lfo_amount * lfo_val + env).clamp(-1.0, 1.0),
    }
}

/// Shape word of the Shape triangle stage, `clip(s17 + s19, 1)`, for a base word `s17`.
#[inline]
pub(super) fn shape_word(base: f32, shape_mod: f32) -> f32 {
    (base + shape_mod).clamp(-1.0, 1.0)
}

/// One stage oscillator sample. With the switch off (`ctrl` none) the stage reads `idle`; with
/// it on it reads `s5`, except Shape square, which reads the knob `square_knob` and `s19`.
/// Returns the output lanes `(x, y)`; they differ only on the word-fed MULTI and SUPER stages.
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn stage_sample(
    state: &mut FwStageState,
    ctrl: Option<CtrlWords>,
    stage: FwStage,
    (t, dt, freq_hz): (f32, f32, f32),
    idle: f32,
    square_knob: f32,
    words: Option<&StageWords>,
    (ring, rate): (&mut HostRing, HostRate),
) -> (f32, f32) {
    if let (Some(c), FwStage::ShapeSquare) = (ctrl, stage) {
        let i_sy = freq_hz / SY_FRAME_RATE_HZ;
        let y = square_wave_mod(t, dt, i_sy, square_knob, c.shape_mod);
        return (y, y);
    }
    let x = ctrl.map_or(idle, |c| c.spread);
    state.sample_at(ring, rate, stage, (t, dt, freq_hz), x, words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 2e-5
    }

    /// Words read in the oracle by `tools/synth_osc_ctrl_law.py`; the depth word there is the ARM
    /// word, so a stored amount `A / 127` of `2 x` the word drives `s5` and `1 x` drives `s19`.
    #[test]
    fn matches_the_oracle_words() {
        // (knob 127ths, envelope level, s5)
        for (knob, env, s5) in [
            (0.0, 0.496_43, 0.496_44),
            (32.0, 0.003_57, 0.255_54),
            (32.0, 0.248_21, 0.500_19),
            (100.0, 0.496_43, 1.0),
        ] {
            let w = ctrl_words(knob / 127.0, 0.0, 0.0, env);
            assert!(close(w.spread, s5), "{knob} {env}: {}", w.spread);
        }
        // knob 64, depth word 0.25 (A/254 form), LFO at `wave + 1 = 0.99999`
        let w = ctrl_words(64.0 / 127.0, 0.5, -0.000_01, 0.0);
        assert!(close(w.spread, 0.753_93), "{}", w.spread);
        // the same depth word 0.25 as the A/127 form of the Shape stages, at `lfo = wave + 1`
        let w = ctrl_words(64.0 / 127.0, 0.25, 0.999_99, 0.0);
        assert!(close(w.shape_mod, 0.25), "{}", w.shape_mod);
    }

    /// Oracle readings of the envelope chain at one pass: `+0.5` gives the level, `-0.5` the rest.
    #[test]
    fn a_negative_amount_reads_the_rest_of_the_envelope() {
        let level = 0.009_47 / 0.5;
        assert!(close(env_term(0.5, level), 0.009_47));
        assert!(close(env_term(-0.5, level), 0.490_52));
        assert_eq!((env_term(-0.5, 0.0), env_term(-0.5, 1.0)), (0.5, 0.0));
        assert_eq!((env_term(0.0, 0.3), env_term(1.0, 0.0)), (0.0, 0.0));
    }

    #[test]
    fn lfo_opens_the_spread_word_and_swings_the_shape_word() {
        let lo = ctrl_words(0.0, 1.0, -1.0, 0.0);
        let hi = ctrl_words(0.0, 1.0, 1.0, 0.0);
        assert_eq!((lo.spread, lo.shape_mod), (0.0, -1.0));
        assert_eq!((hi.spread, hi.shape_mod), (1.0, 1.0));
        // no LFO destination: the knob alone
        assert_eq!(ctrl_words(0.3, 0.0, 1.0, 0.0).spread, 0.3);
    }

    #[test]
    fn words_are_clipped() {
        assert_eq!(ctrl_words(0.9, 0.0, 0.0, 0.5).spread, 1.0);
        assert_eq!(ctrl_words(0.1, 0.0, 0.0, -0.5).spread, 0.0);
        assert_eq!(ctrl_words(0.0, 1.0, 1.0, 1.0).shape_mod, 1.0);
        assert_eq!(shape_word(0.5, 1.0), 1.0);
        assert_eq!(shape_word(0.2, -0.7), 0.2 - 0.7);
    }
    /// Envelope readings of `tools/synth_osc_ctrl_law.py` at level 0.01136: both signs, and the
    /// key byte 64 and 127 of the velocity factor `G / 128`.
    #[test]
    fn env_term_equals_the_oracle_readings_of_both_signs() {
        for (amount, factor, want) in [
            (-0.5, 1.0, 0.494_31),
            (-0.5, 0.5, 0.247_16),
            (-0.5, 1.0, 0.494_32),
            (0.5, 0.5, 0.002_84),
            (-0.15, 1.0, 0.148_29),
            (0.15, 0.5, 0.000_85),
        ] {
            let got = factor * env_term(amount, 0.011_36);
            assert!(close(got, want), "{amount} {factor}: {got}");
        }
    }
    /// ARM words of destination Osc Ctrl (`synth-lfo-arm-words.csv`, destination 1): the offset
    /// word `DM(0xC13A9)` and the depth word `DM(0xE02F0) = A / 254`.
    #[test]
    fn lfo_offset_and_depth_equal_the_arm_words() {
        let csv = include_str!("../../../../docs/research/data/synth-lfo-arm-words.csv");
        let mut rows = 0;
        for line in csv.lines().filter(|l| l.starts_with("1,")) {
            let f: Vec<&str> = line.split(',').collect();
            let amount: f32 = f[1].parse().unwrap();
            let word = f32::from_bits(u32::from_str_radix(&f[3][2..], 16).unwrap());
            match f[2] {
                "0xc13a9" => assert_eq!(word, LFO_OFFSET),
                "0xe02f0" => {
                    assert!(
                        (word - SPREAD_DEPTH_SCALE * amount / 127.0).abs() < 1e-7,
                        "{line}"
                    );
                }
                _ => continue,
            }
            rows += 1;
        }
        assert!(rows >= 8, "{rows}");
    }
}
