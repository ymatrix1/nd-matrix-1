//! The modulation depth `x = DM(I2-5)` of the firmware FM stage: the Osc Ctrl spread word `s5`.
//!
//! Knob and LFO follow [`crate::synth::fw_osc_ctrl`] (`docs/research/synth-osc-ctrl-law.md`; the
//! stage reads `DM(-5, I2)`). VERIFIED (oracle readings of `tools/synth_osc_ctrl_law.py`, test
//! `negative_amount_and_velocity_equal_the_oracle_readings`) on top of it: a negative Osc Env
//! Amount reads inverted, `|amount| * (1 - level)`, and with Osc Env velocity the whole envelope
//! term is scaled by the key byte factor. The LLE readings of `pno2:0xC1F91`
//! (`docs/research/fm-wave-lle-compare.md` s3) are recorded numbers, not re-run.

use crate::synth::fw_osc_ctrl::{ctrl_words, env_term};
use crate::synth::fw_velocity::{filter_factor, key_byte};

/// The inputs of one sample's depth.
#[derive(Debug, Clone, Copy, Default)]
pub struct Depth {
    /// Osc Ctrl knob, `0..=1`.
    pub knob: f32,
    /// LFO amount `0..=1`, zero unless the LFO points at Osc Ctrl.
    pub lfo_amount: f32,
    /// LFO value `-1..=1`.
    pub lfo_val: f32,
    /// Osc Env Amount `-1..=1`, zero when the envelope points at pitch.
    pub env_amount: f32,
    /// Oscillator envelope level `0..=1`.
    pub env_level: f32,
    /// Note velocity `0..=1` when Osc Env velocity is on.
    pub velocity: Option<f32>,
}

impl Depth {
    /// The depth `0..=1`; non-finite inputs give 0.
    pub fn value(self) -> f32 {
        let velocity = self.velocity.map_or(1.0, |v| filter_factor(key_byte(v)));
        let level = self.env_level.clamp(0.0, 1.0);
        // `g a L` for a positive amount, `g |a| (1 - L)` for a negative one
        let env = velocity * env_term(self.env_amount, level);
        let x = ctrl_words(self.knob, self.lfo_amount, self.lfo_val, env).spread;
        if x.is_finite() {
            x
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The LLE readings of `pno2:0xC1F91`: `(knob, amount, level, velocity, x)`.
    #[test]
    fn the_law_reproduces_the_lle_readings() {
        let v100 = Some(100.0 / 127.0);
        for (ctrl, amount, level, velocity, x) in [
            (0.252, 0.0, 1.0, None, 0.252),
            (0.0, 0.5, 1.0, None, 0.5),
            (0.0, 1.0, 1.0, None, 1.0),
            (0.504, 0.5, 1.0, None, 1.0),
            (0.504, -0.5, 1.0, None, 0.504),
            (0.0, -1.0, 1.0, None, 0.0),
            (0.0, -0.5, 0.0, None, 0.5),
            (0.252, -0.5, 0.0, None, 0.752),
            (0.252, 0.5, 0.0, None, 0.252),
            (0.0, 1.0, 1.0, v100, 0.7656),
            // negative amount with velocity: the factor scales the whole envelope term
            (0.0, -0.5, 1.0, v100, 0.0),
            (0.0, -0.5, 0.0, v100, 0.3828),
            (0.0, -1.0, 0.0, v100, 0.7656),
            (0.252, -0.5, 0.0, v100, 0.6348),
        ] {
            let got = Depth {
                knob: ctrl,
                env_amount: amount,
                env_level: level,
                velocity,
                ..Depth::default()
            }
            .value();
            assert!((got - x).abs() < 2e-3, "{ctrl} {amount} {level}: {got}");
        }
    }

    #[test]
    fn the_lfo_adds_upward_and_bad_input_stays_in_range() {
        let lfo = |lfo_val: f32| {
            Depth {
                knob: 0.2,
                lfo_amount: 0.5,
                lfo_val,
                ..Depth::default()
            }
            .value()
        };
        assert!((lfo(-1.0) - 0.2).abs() < 1e-6 && (lfo(1.0) - 0.7).abs() < 1e-6);
        let bad = |knob: f32, env_amount: f32| {
            Depth {
                knob,
                env_amount,
                env_level: 1.0,
                ..Depth::default()
            }
            .value()
        };
        assert_eq!(bad(2.0, 1.0), 1.0);
        assert_eq!(bad(f32::NAN, 0.0), 0.0);
    }

    fn layer(amount: f32, unison: u8) -> Vec<[f32; 2]> {
        use crate::synth::{FmProgram, SynthLayer, SynthOscMode};
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Fm;
        s.filter_on = false;
        s.fw_fm_voice = true;
        s.fw_fm_program = FmProgram::select(1, 0, 2);
        s.fm_amount = 0.0;
        s.osc_env_amount = amount;
        s.osc_env_decay_sec = 45.0;
        s.unison = unison;
        s.note_on(60, 100);
        (0..4_800).map(|_| s.render_frame()).collect()
    }

    /// The engine path: with Osc Ctrl at 0, a positive Osc Env Amount held at level 1 modulates
    /// (`x = 1`) while a negative one does not (`x = 0`, `Chrome Layer`'s law).
    #[test]
    fn the_engine_reads_the_envelope_into_the_depth() {
        let rms_of_difference = |a: &[[f32; 2]], b: &[[f32; 2]]| {
            let d: f32 = a.iter().zip(b).map(|(x, y)| (x[0] - y[0]).powi(2)).sum();
            (d / a.len() as f32).sqrt()
        };
        // after the envelope attack
        let held = |amount: f32| layer(amount, 0).split_off(2_400);
        let off = held(0.0);
        assert!(rms_of_difference(&off, &held(1.0)) > 1e-2);
        assert!(rms_of_difference(&off, &held(-1.0)) < 1e-3);
    }

    /// The engine path: Unison reaches the firmware FM voice as a stereo spread.
    #[test]
    fn the_engine_plays_unison_in_stereo() {
        assert!(layer(0.5, 0).iter().all(|f| f[0] == f[1]));
        assert!(layer(0.5, 2).iter().any(|f| (f[0] - f[1]).abs() > 1e-4));
    }
    /// Envelope readings of `tools/synth_osc_ctrl_law.py` (oracle, level 0.01136): a negative
    /// amount reads `|a| (1 - L)`; key byte 127 leaves it, a lower byte scales it by `G / 128`
    /// (the oracle reading at byte 64 is 0.24716, scaled here to byte 63 which a key can send).
    #[test]
    fn negative_amount_and_velocity_equal_the_oracle_readings() {
        let at = |g: u8| {
            (1..=127u8)
                .map(|v| f32::from(v) / 127.0)
                .find(|v| key_byte(*v) == g)
                .expect("key byte")
        };
        for (velocity, want) in [
            (None, 0.494_31),
            (Some(at(63)), 0.247_16 * 63.0 / 64.0),
            (Some(at(127)), 0.494_32),
        ] {
            let got = Depth {
                knob: 0.0,
                lfo_amount: 0.0,
                lfo_val: 0.0,
                env_amount: -0.5,
                env_level: 0.011_36,
                velocity,
            }
            .value();
            assert!((got - want).abs() < 2e-5, "{velocity:?}: {got} {want}");
        }
    }
}
