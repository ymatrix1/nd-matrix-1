//! Frame-by-frame adapter around the firmware `VIBE` routine ([`super::fw_vibe`], `kFx2Type`
//! 6 and 7, `0x123C84`) with the words of the FX image and the laws of `kFx2Amt` / `kFx2Rate`
//! (`FirmwareFx::mod2`, the default since D163).
//!
//! The routine processes whole blocks of two stereo frames; by default the stage collects 4
//! frames and releases them one call later: **latency 4 frames (83 us at 48 kHz)**. The phase
//! increment word is scaled by `FIRMWARE_FRAME_RATE_HZ / sample_rate`, the tap delay word (`-600`
//! words, 300 frames of the 512 frame ring) by the inverse so that it keeps its duration in
//! seconds (ASSUMED: the all-pass and biquad coefficients stay those of the DSP frame rate).
//!
//! The firmware makes one call per pass on 2 frames of 43,402.34 Hz, so the 4 frame default runs
//! the LFO and the per call smoothers at half speed; `FirmwareFx::mod_call_rate` makes one call
//! per 2 frames ([`super::fw_call`], `docs/research/fx-mod-call-rate.md`).
//!
//! Provenance (`docs/research/fx-mod2-types.md` s6): the routine is VERIFIED against the oracle;
//! the static words are the image row of the piano / synth unit (`0xC17A0`, `0xC16FE`, dump of
//! OS v1.66) and the words of the type switch (`fx-type-words.csv`, piano kind, the organ unit's
//! are the same; synth layers have their own behind `FirmwareFx::mod2_unit_words`,
//! `docs/research/fx-mod2-unit-port.md`); the laws are the closed forms of `fx-param-fits.csv` (11 samples each:
//! VERIFIED at the samples).
//!
//! Type 7 (variation): the firmware replaces both filters of the output loop by constants
//! ([`VARIATION_WORDS`], `FirmwareFx::mod2_variation_words`, default since D1314b). Without the switch
//! type 7 plays the words of type 6. `docs/research/fx-mod2-variations.md`.
//!
//! Check: `the_type_words_are_the_captured_words_of_the_piano_unit`.

use super::fw_call::CallFrames;
use super::fw_chorus::{CTX_I1, RING_BASE};
use super::fw_mod2_run::{process, Mod2State, Routine, CTX_N};
use super::fw_mod2_unit;

/// Image row words (VERIFIED by dump, synth and piano unit rows agree): offset, word.
///
/// Check: `the_image_row_words_are_the_image_words`.
const IMAGE: [(i32, u32); 4] = [
    (-5, 0x3F80_0000),
    (-4, 0xBF80_0000),
    (-1, 0x3D80_0000),
    (0, 0x3D9F_FF79),
];
/// Words of the type switch, piano kind (`fx-type-words.csv`): offset, word. `c[-2]` (depth) and
/// `c[-23]` (phase increment) are the parameter targets and set by [`FwVibeStage::set_params`].
const TYPE_WORDS: [(i32, u32); 10] = [
    (-3, 0),
    (-8, 0xBF75_1DD9),
    (-9, 0x3CAE_2280),
    (-12, 0x3F53_D8A3),
    (-13, 0x3F69_EC52),
    (-18, 0xBF53_D8A3),
    (-19, 0x3F75_1DD9),
    (-20, 0x3DB0_9D72),
    (-21, 0x3F7A_8EEC),
    (3, 0x3FC9_006A),
];
/// The words of `kFx2Type` 7 that differ from [`TYPE_WORDS`]: offset, word. VERIFIED: the organ,
/// piano and synth units hold these after entering type 7 from power on, from type 6 and from
/// type 6 by way of `PHAS` in the ARM harness (`python tools/fx_mod2_variation.py words`); from
/// power on they are already there (image row and boot messages). `c[-9]` and `c[-8]` at 1.0
/// with the other six at 0
/// silence the delayed tap and leave the all-pass output flat (test
/// `the_variation_is_flat_and_drops_the_delayed_copy`).
const VARIATION_WORDS: [(i32, u32); 8] = [
    (-8, 0x3F80_0000),
    (-9, 0x3F80_0000),
    (-12, 0),
    (-13, 0),
    (-18, 0),
    (-19, 0),
    (-20, 0),
    (-21, 0),
];
/// Image words `c[2]` (`0x3FBE0029`), the delay `c[-0x20]` (`-600` words) of the image row.
const GAIN_WORD: u32 = 0x3FBE_0029;
const DELAY_WORD: u32 = (-600i32) as u32;

/// Firmware `VIBE` stage plus the 4-frame buffers.
#[derive(Debug, Clone)]
pub(super) struct FwVibeStage {
    st: Mod2State,
    scale: f64,
    /// The synth unit's words ([`FwVibeStage::new_synth`]).
    synth: bool,
    calls: CallFrames,
    /// Which words are in: [`VARIATION_WORDS`] or those of type 6.
    variation: bool,
}

fn index(offset: i32) -> usize {
    (offset + 0x20) as usize
}

impl FwVibeStage {
    /// Whether the stage holds the synth unit's words.
    pub(super) fn synth(&self) -> bool {
        self.synth
    }

    /// The context and rings (live install export).
    pub(super) fn state(&self) -> &Mod2State {
        &self.st
    }
}

/// `c[-2]`, the depth: `v / 128`, the captured word `0x3F7FFFFE` at `v = 127` (VERIFIED at the 11
/// samples of `fx-param-fits.csv`).
///
/// Check: `the_closed_forms_equal_the_arm_words_at_every_dense_value`.
fn depth_word(amount: u32) -> u32 {
    if amount >= 127 {
        0x3F7F_FFFE
    } else {
        (amount as f32 / 128.0).to_bits()
    }
}

/// `c[-23]`: `0x3200 + 512 floor(v^2 / 4)` (VERIFIED at the 11 samples, exact integers).
///
/// Check: `the_closed_forms_equal_the_arm_words_at_every_dense_value`.
fn rate_word(rate: u32) -> u32 {
    0x3200 + 512 * ((rate * rate) >> 2)
}

impl FwVibeStage {
    /// Stage for `kFx2Rate` and `kFx2Amt` in `0..=127`, at `sample_rate`.
    pub(super) fn new(rate: u32, amount: u32, fs: f32) -> Self {
        let mut state = Mod2State::new();
        let ctx: &mut [u32; CTX_N] = &mut state.ctx;
        for (o, w) in IMAGE.into_iter().chain(TYPE_WORDS) {
            ctx[index(o)] = w;
        }
        ctx[index(2)] = GAIN_WORD;
        let scale = crate::organ::FIRMWARE_FRAME_RATE_HZ / f64::from(fs);
        // The tap in words (pairs), rescaled to the engine rate and kept even.
        let tap = (f64::from(DELAY_WORD as i32) / scale / 2.0).round() as i32 * 2;
        ctx[index(-0x20)] = tap as u32;
        ctx[index(-0x1F)] = RING_BASE;
        ctx[index(-0x1E)] = RING_BASE;
        ctx[index(-0x16)] = CTX_I1 - 0x19;
        let mut st = Self {
            st: state,
            scale,
            synth: false,
            calls: CallFrames::default(),
            variation: false,
        };
        st.set_params(rate, amount);
        st
    }

    /// The stage of a synth layer (`FirmwareFx::mod2_unit_words`): the port at the firmware
    /// frame rate with the synth unit's words, to be run at [`fw_mod2_unit::UNIT_RATE_HZ`].
    pub(super) fn new_synth(rate: u32, amount: u32) -> Self {
        let mut st = Self::new(rate, amount, fw_mod2_unit::UNIT_RATE_HZ / 2.0);
        st.synth = true;
        st.set_variation(false);
        for &(o, w) in &fw_mod2_unit::VIBE_BOOT {
            st.st.ctx[index(o)] = w;
        }
        st
    }

    /// Writes the targets of `kFx2Rate` and `kFx2Amt` (the routine has no smoothers here).
    pub(super) fn set_params(&mut self, rate: u32, amount: u32) {
        let inc = (f64::from(rate_word(rate.min(127))) * self.scale).round() as u32;
        self.st.ctx[index(-0x17)] = inc;
        self.st.ctx[index(-2)] = depth_word(amount.min(127));
    }

    /// Selects the type switch words: [`VARIATION_WORDS`] (`kFx2Type` 7) or those of type 6.
    /// Entering the variation clears the state of the direct section, `c[-7]` and its SIMD
    /// partner `c[-6]`: with `c[-9] = c[-8] = 1` it is `s' = -s`, so a leftover value would ring
    /// at half the frame rate for ever. A deliberate difference: the ARM writes no state word on
    /// the switch, so the hardware may keep it (not measured).
    pub(super) fn set_variation(&mut self, on: bool) {
        if on && !self.variation {
            self.st.ctx[index(-7)] = 0;
            self.st.ctx[index(-6)] = 0;
        }
        self.variation = on;
        let words: &[(i32, u32)] = if on { &VARIATION_WORDS } else { &TYPE_WORDS };
        for &(o, w) in words {
            self.st.ctx[index(o)] = w;
        }
        if self.synth && !on {
            for &(o, w) in &fw_mod2_unit::VIBE_FILTERS {
                self.st.ctx[index(o)] = w;
            }
        }
    }

    /// Pushes one frame and returns the frame of the previous block at the same position.
    #[inline]
    pub(super) fn process_frame(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let st = &mut self.st;
        self.calls
            .push(frame, |block| process(Routine::Vibe, st, block))
    }

    /// Selects the firmware call rate (`FirmwareFx::mod_call_rate`): one call per 2 frames.
    pub(super) fn set_short_calls(&mut self, short: bool) {
        self.calls.set_short(short);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_mod2_dense_golden as g;
    use super::*;

    fn run(rate: u32, amount: u32, n: usize) -> Vec<[f32; 2]> {
        let mut st = FwVibeStage::new(rate, amount, 48_000.0);
        (0..n)
            .map(|i| st.process_frame([((i as f32) * 0.05).sin(), ((i as f32) * 0.031).cos()]))
            .collect()
    }

    #[test]
    fn the_laws_hit_the_captured_samples() {
        assert_eq!(rate_word(0), 0x3200);
        assert_eq!(rate_word(1), 0x3200);
        assert_eq!(rate_word(2), 0x3400);
        assert_eq!(rate_word(15), 0xA200);
        assert_eq!(rate_word(63), 0x7_F200);
        assert_eq!(rate_word(127), 0x1F_B200);
        assert_eq!(depth_word(0), 0);
        assert_eq!(depth_word(15), 0x3DF0_0000);
        assert_eq!(depth_word(63), 0x3EFC_0000);
        assert_eq!(depth_word(127), 0x3F7F_FFFE);
    }

    #[test]
    fn the_stage_runs_finite_with_a_four_frame_latency() {
        for (rate, amount) in [(0, 0), (60, 100), (127, 127)] {
            let out = run(rate, amount, 6000);
            assert!(out
                .iter()
                .all(|f| f.iter().all(|x| x.is_finite() && x.abs() < 8.0)));
            assert!(out[..4].iter().all(|f| *f == [0.0, 0.0]), "latency");
            assert!(out.iter().skip(4).any(|f| f[0] != 0.0), "{rate} {amount}");
        }
    }

    /// Output level over input level, in dB, of a settled sine at depth 0.
    fn gain_db(variation: bool, hz: f64) -> f64 {
        let fs = crate::organ::FIRMWARE_FRAME_RATE_HZ;
        let mut st = FwVibeStage::new(0, 0, fs as f32);
        st.set_variation(variation);
        let (mut e_in, mut e_out) = (0f64, 0f64);
        for i in 0..40_000usize {
            let x = (0.25 * (std::f64::consts::TAU * hz * i as f64 / fs).sin()) as f32;
            let y = st.process_frame([x, x])[0];
            if i > 20_000 {
                e_in += f64::from(x * x);
                e_out += f64::from(y * y);
            }
        }
        10.0 * (e_out / e_in).log10()
    }

    #[test]
    fn the_variation_is_flat_and_drops_the_delayed_copy() {
        for hz in [200.0, 800.0, 2000.0, 6000.0, 12_000.0] {
            let v = gain_db(true, hz);
            assert!(v.abs() < 0.05, "variation at {hz} Hz: {v} dB");
        }
        // the base type combs the delayed copy against the direct path
        assert!(gain_db(false, 800.0) < -3.0);
    }

    #[test]
    fn the_variation_treats_both_channels_alike() {
        let split = |variation| {
            let mut st = FwVibeStage::new(60, 100, 48_000.0);
            st.set_variation(variation);
            (0..48_000).fold(0f32, |m, i| {
                let x = 0.25 * ((i as f32) * 0.05).sin();
                let y = st.process_frame([x, 0.5 * x]);
                m.max((y[1] - 0.5 * y[0]).abs())
            })
        };
        assert!(split(true) < 1.0e-6, "{}", split(true));
        // the plain type sweeps the two channels apart, so the check can tell them apart
        assert!(split(false) > 0.05, "{}", split(false));
    }

    #[test]
    fn switching_to_the_variation_leaves_no_tone_behind() {
        let mut st = FwVibeStage::new(60, 100, 48_000.0);
        for i in 0..4_001 {
            st.process_frame([((i as f32) * 0.3).sin(), ((i as f32) * 0.21).cos()]);
        }
        st.set_variation(true);
        let tail: Vec<[f32; 2]> = (0..48_000).map(|_| st.process_frame([0.0; 2])).collect();
        let peak = tail[24_000..]
            .iter()
            .flatten()
            .fold(0f32, |m, x| m.max(x.abs()));
        assert!(peak < 1.0e-6, "{peak}");
    }

    #[test]
    fn switching_the_variation_back_restores_the_type_words() {
        let plain = FwVibeStage::new(60, 60, 48_000.0);
        let mut st = FwVibeStage::new(60, 60, 48_000.0);
        st.set_variation(true);
        assert_ne!(st.st.ctx, plain.st.ctx);
        st.set_variation(false);
        assert_eq!(st.st.ctx, plain.st.ctx);
    }

    #[test]
    fn a_faster_rate_word_gives_a_faster_phase() {
        let phase = |rate| {
            let mut st = FwVibeStage::new(rate, 50, 48_000.0);
            for _ in 0..400 {
                st.process_frame([0.1, 0.1]);
            }
            st.st.ctx[index(-0x19)]
        };
        assert_ne!(phase(0), phase(100));
    }

    #[test]
    fn the_tap_keeps_its_duration_when_the_engine_rate_changes() {
        let tap = |fs: f32| FwVibeStage::new(60, 60, fs).st.ctx[index(-0x20)] as i32;
        let f = crate::organ::FIRMWARE_FRAME_RATE_HZ as f32;
        assert_eq!(tap(f), -600, "at the DSP frame rate the image word");
        let (a, b) = (tap(48_000.0), tap(96_000.0));
        assert!((-700..-640).contains(&a), "{a}");
        assert!(
            ((b as f32 / a as f32) - 2.0).abs() < 0.01,
            "twice the rate, twice the words"
        );
        assert!(a % 2 == 0 && b % 2 == 0, "pairs");
    }

    #[test]
    fn the_depth_changes_the_output() {
        let a = run(60, 10, 3000);
        let b = run(60, 120, 3000);
        assert_ne!(a, b);
    }

    #[test]
    fn the_closed_forms_equal_the_arm_words_at_every_dense_value() {
        // VERIFIED at the 44 dense values of the ARM harness capture (`tests_mod2_dense_golden`).
        for &(ty, kind, _off, pts) in g::ARM_WORDS.iter().filter(|w| w.0 == 6) {
            for &(v, word) in pts {
                let got = if kind == "Amt" {
                    depth_word(v)
                } else {
                    rate_word(v)
                };
                assert_eq!(got, word, "type {ty} {kind} v {v}");
            }
        }
    }

    #[test]
    fn the_image_row_words_are_the_image_words() {
        use super::super::fw_params::fx_verified_words::word;
        for (off, w) in IMAGE {
            assert_eq!(w, word(&format!("vibe_image_{off}")), "c[{off}]");
        }
        assert_eq!(GAIN_WORD, word("vibe_image_2"));
        assert_eq!(DELAY_WORD, word("vibe_image_-32"));
    }

    #[test]
    fn the_type_words_are_the_captured_words_of_the_piano_unit() {
        let csv = include_str!("../../../../docs/research/data/fx-type-words.csv");
        for (off, word) in TYPE_WORDS {
            let tail = format!("0x{word:08x},piano");
            let found = csv.lines().any(|l| {
                let c: Vec<&str> = l.split(',').collect();
                c[..2] == ["Fx2", "6"] && c[4] == off.to_string() && l.ends_with(&tail)
            });
            assert!(found, "c[{off}] = {word:#010x}");
        }
    }
}
