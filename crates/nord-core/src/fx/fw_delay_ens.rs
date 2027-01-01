//! The delay feedback effect `ENS` of the booted firmware (`kDlyFbFxType` 2 and 3), opt-in
//! through `FirmwareFx::delay_fb_ens` (`--fx-delay-fb-ens`).
//!
//! The delay unit installs a second stage after the delay, on the same buffer: routine `0x1243EF`
//! of FX core 1. It is the Mod 2 ensemble (`0x123A7B` of FX core 2, [`super::fw_ens`]) with its
//! table at another address, so the whole delay output, dry signal included, goes once through
//! the ensemble. It is not inside the feedback loop.
//!
//! Routine equivalence VERIFIED against local OS v1.66 FX SRAM images (`core1_sram.bin`,
//! `core2_sram.bin`): `0x1243EF` and `0x123A7B` match on 370 of 371 parcels, differing only at
//! `0x1243FC` (table address), and share the identical 1025-word waveform table
//! (`tools/fx_delay_ens.py`, `tools/verify_fx_mod1rate_delay_ens.py`). ARM word parity (rate 64 /
//! variation 96, amount law falling with `kDlyFbkAmt`, independent of `kDlyMix`) VERIFIED on
//! unit 0 and unit 4 at `kDlyFbkAmt` `{0, 1, 64, 127}` (96 words, 0 diffs;
//! `tools/fx_delay_ens.py words`, `test_fw_delay_ens_constants_and_amount_law`). EMPIRICAL: the
//! stage processes the delay output (`tools/fx_delay_ens.py wiring`, live oracle),
//! `docs/research/fx-delay-ens.md`. ASSUMED: no hardware recording confirms that the dry note is
//! processed. The organ unit installs no such stage.

use super::fw_mod2_law_stage::FwLawStage;
use super::{DelayFeedbackFx, DelayUnit, LayerFxChain};

/// `kFx2Type` of the Mod 2 `ENS`: the words of both delay types are its words.
const MOD2_TYPE: u8 = 8;
/// `kFx2Rate` of the words the delay installs: plain, variation. VERIFIED against the booted OS
/// v1.66 ARM on unit 0 and unit 4 at `kDlyFbkAmt` `{0, 1, 64, 127}` (0 diffs against Mod 2 type 8
/// at these rates, `tools/fx_delay_ens.py words`) and pinned by
/// `test_fw_delay_ens_constants_and_amount_law`.
const RATE: [u32; 2] = [64, 96];
/// Amount at `kDlyFbkAmt` 0 and at 127: plain, variation. VERIFIED (words).
///
/// Check: `the_words_at_the_unit_rate_are_the_words_of_the_arm`.
const AMOUNT_AT_ZERO: [u32; 2] = [32, 60];
const AMOUNT_AT_FULL: [u32; 2] = [10, 30];
/// Largest depth word: the longest tap, `(167 + 136.8) depth + 2` frames, stays inside the 256
/// frame ring. It only acts near 192 kHz (ASSUMED: the hardware never scales the depth).
const DEPTH_MAX: f32 = 0.816;

/// The amount of the delay ensemble for a delay `feedback` in `0..=1`:
/// `hi - ceil((hi - lo) fb / 127)` of the 7 bit `kDlyFbkAmt` value `fb`.
/// VERIFIED: all 128 values of both types on a synth and a piano unit (`tools/fx_delay_ens.py`).
pub(super) fn amount(variation: bool, feedback: f32) -> u32 {
    let fb = (feedback.clamp(0.0, 1.0) * 127.0).round() as u32;
    let i = usize::from(variation);
    let (hi, lo) = (AMOUNT_AT_ZERO[i], AMOUNT_AT_FULL[i]);
    hi - ((hi - lo) * fb).div_ceil(127)
}

/// The words of a stage: variation and amount.
type Params = (bool, u32);

/// Writes the words of the delay install into `st`. The level word is the Mod 2 one at the
/// amount. A synth unit runs at twice the frame rate and gets the depth words of twice the amount
/// (EMPIRICAL, recorded words), which keeps the delays in time; here the depth follows the chain rate.
fn set_words(st: &mut FwLawStage, unit: DelayUnit, (variation, amount): Params, fs: f32) {
    let depth = match unit {
        DelayUnit::Synth => 2 * amount,
        DelayUnit::Piano | DelayUnit::Organ => amount,
    };
    let scale = (f64::from(fs) / unit.frame_rate_hz()) as f32;
    let rate = RATE[usize::from(variation)];
    st.set_ens_delay(rate, amount, depth, scale, DEPTH_MAX);
}

/// A new stage in the state every start uses: one call per 2 frames, the firmware rate.
fn fresh(unit: DelayUnit, params: Params, fs: f32) -> Option<FwLawStage> {
    let mut st = FwLawStage::new(MOD2_TYPE, RATE[usize::from(params.0)], params.1, fs)?;
    st.set_short_calls(true);
    set_words(&mut st, unit, params, fs);
    Some(st)
}

/// The stage of a chain: built on first use (or by `reserve_firmware_stages`), re-initialised in
/// place when it starts again.
#[derive(Debug, Clone, Default)]
pub(super) struct DelayEns {
    stage: Option<Box<FwLawStage>>,
    /// The words the running stage holds; `None` while the effect is off.
    live: Option<Params>,
}

impl DelayEns {
    /// Allocates the stage ahead of the first use (no allocation on the audio path).
    pub(super) fn reserve(&mut self, unit: DelayUnit, fs: f32) {
        if self.stage.is_none() {
            self.stage = fresh(unit, (false, AMOUNT_AT_ZERO[0]), fs).map(Box::new);
        }
    }

    /// The effect is off: the next start begins from an empty ring.
    pub(super) fn park(&mut self) {
        self.live = None;
    }

    /// Pushes one frame of the delay output through the ensemble.
    #[inline]
    fn process(&mut self, unit: DelayUnit, params: Params, fs: f32, frame: [f32; 2]) -> [f32; 2] {
        let was = self.live.replace(params);
        match (&mut self.stage, was) {
            (Some(st), Some(old)) => {
                if old != params {
                    set_words(st, unit, params, fs);
                }
            }
            (Some(st), None) => {
                if let Some(new) = fresh(unit, params, fs) {
                    **st = new;
                }
            }
            (slot, _) => *slot = fresh(unit, params, fs).map(Box::new),
        }
        match &mut self.stage {
            Some(st) => st.process_frame(frame),
            None => frame,
        }
    }
}

impl LayerFxChain {
    /// Whether the delay feedback effect runs as the firmware ensemble on the delay output.
    pub(super) fn delay_ens_active(&self) -> bool {
        self.firmware_fx.delay_fb_ens
            && self.delay_fx == DelayFeedbackFx::Ensemble
            && !self.organ_unit
    }

    /// The stage after the delay: passes `frame` through unchanged unless the ensemble is active.
    #[inline]
    pub(super) fn process_delay_ens(&mut self, frame: [f32; 2]) -> [f32; 2] {
        if !self.delay_ens_active() {
            self.delay_ens.park();
            return frame;
        }
        let params = (
            self.delay_fx_variation,
            amount(self.delay_fx_variation, self.delay_knob()),
        );
        self.delay_ens
            .process(self.delay_unit, params, self.sample_rate, frame)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fw_mod2_tables::ENS_TABLE;
    use super::*;

    const FS: f32 = 43_402.344;

    fn chain(on: bool, fx: DelayFeedbackFx, variation: bool) -> LayerFxChain {
        let mut c = LayerFxChain::new_native(FS);
        c.delay_enabled = true;
        c.delay_time_ms = 20.0;
        c.delay_feedback = 0.5;
        c.delay_mix = 0.5;
        c.delay_fx = fx;
        c.delay_fx_variation = variation;
        c.firmware_fx.delay_fb_ens = on;
        c
    }

    fn render(c: &mut LayerFxChain, n: usize) -> Vec<[f32; 2]> {
        (0..n)
            .map(|i| {
                let x = if i < 400 {
                    (i as f32 * 0.14).sin() * 0.5
                } else {
                    0.0
                };
                c.process_delay(x, x, 120.0, 1.0 / FS)
            })
            .collect()
    }

    /// `c[-3], c[2], c[3], c[4]` as floats and the rate word `c[-6]`.
    fn words(unit: DelayUnit, params: Params, fs: f32) -> ([f32; 4], u32) {
        let st = fresh(unit, params, fs).unwrap();
        let ctx = |o| st.word(o);
        ([-3, 2, 3, 4].map(|o| f32::from_bits(ctx(o))), ctx(-6))
    }

    #[test]
    fn the_amount_falls_with_the_feedback_of_the_type() {
        let at = |v, fb: u32| amount(v, fb as f32 / 127.0);
        assert_eq!([0, 1, 64, 127].map(|fb| at(false, fb)), [32, 31, 20, 10]);
        assert_eq!([0, 1, 64, 127].map(|fb| at(true, fb)), [60, 59, 44, 30]);
    }

    #[test]
    fn the_words_at_the_unit_rate_are_the_words_of_the_arm() {
        let f = f32::from_bits;
        // unit, variation, feedback, `c[-3]`, `c[2] = c[3]`, `c[4]` as captured.
        #[rustfmt::skip]
        let want = [
            (DelayUnit::Synth, false, 0.0, 0x3ed3_3330, 0x3e80_0000, 0x3e4c_ccc8),
            (DelayUnit::Synth, false, 1.0, 0x3eb6_28f0, 0x3da0_0000, 0x3d80_0000),
            (DelayUnit::Synth, true, 0.0, 0x3ef8_28f0, 0x3ef0_0000, 0x3ec0_0000),
            (DelayUnit::Synth, true, 1.0, 0x3ed0_8f58, 0x3e70_0000, 0x3e40_0000),
            (DelayUnit::Piano, false, 0.0, 0x3ed3_3330, 0x3e00_0000, 0x3dcc_ccc0),
            (DelayUnit::Piano, false, 1.0, 0x3eb6_28f0, 0x3d20_0000, 0x3d00_0000),
            (DelayUnit::Piano, true, 0.0, 0x3ef8_28f0, 0x3e70_0000, 0x3e40_0000),
            (DelayUnit::Piano, true, 1.0, 0x3ed0_8f58, 0x3df0_0000, 0x3dc0_0000),
        ];
        for (unit, variation, fb, level, depth, third) in want {
            let fs = unit.frame_rate_hz() as f32;
            let (got, rate) = words(unit, (variation, amount(variation, fb)), fs);
            let arm = [f(level), f(depth), f(depth), f(third)];
            for (g, w) in got.iter().zip(arm) {
                assert!((g - w).abs() < 1.0e-6, "{unit:?} {variation} {fb}: {g} {w}");
            }
            // The phase step is per call: scaled by `F / fs`.
            let per_call = if variation { 0xf200 } else { 0xb200 };
            let ratio = crate::organ::FIRMWARE_FRAME_RATE_HZ / f64::from(fs);
            assert_eq!(rate, (f64::from(per_call) * ratio).round() as u32);
        }
    }

    #[test]
    fn the_depth_follows_the_chain_rate_and_stays_in_the_ring() {
        let synth = words(DelayUnit::Synth, (false, 32), 48_000.0).0;
        let piano = words(DelayUnit::Piano, (false, 32), 48_000.0).0;
        // Both units give the same delay in seconds, and the level word is not scaled.
        for (a, b) in synth.iter().zip(piano) {
            assert!((a - b).abs() < 1.0e-5, "{synth:?} {piano:?}");
        }
        assert!((piano[1] - 0.125 * 48_000.0 / FS).abs() < 1.0e-6);
        let high = words(DelayUnit::Synth, (true, 60), 192_000.0).0;
        assert_eq!(high[1], DEPTH_MAX);
        // The longest tap of the table (base 167 frames) stays inside the 256 frame ring.
        let top = ENS_TABLE
            .iter()
            .map(|&w| f32::from_bits(w).abs())
            .fold(0.0, f32::max);
        assert!((167.0 + top) * DEPTH_MAX + 2.0 < 256.0, "{top}");
    }

    #[test]
    fn the_ensemble_runs_on_the_whole_delay_output_and_not_in_the_loop() {
        for variation in [false, true] {
            let got = render(&mut chain(true, DelayFeedbackFx::Ensemble, variation), 4000);
            let plain = render(&mut chain(false, DelayFeedbackFx::Off, variation), 4000);
            let params = (variation, amount(variation, 0.5));
            let mut st = fresh(DelayUnit::Synth, params, FS).unwrap();
            let want: Vec<_> = plain.iter().map(|&f| st.process_frame(f)).collect();
            assert!(got == want, "variation {variation}");
            assert!(got[2..400] != plain[..398], "the dry note is processed too");
        }
    }

    #[test]
    fn a_change_of_type_moves_the_words_of_the_running_stage() {
        let mut c = chain(true, DelayFeedbackFx::Ensemble, false);
        render(&mut c, 100);
        c.delay_fx_variation = true;
        render(&mut c, 1);
        assert_eq!(c.delay_ens.live, Some((true, amount(true, 0.5))));
        let st = c.delay_ens.stage.as_ref().unwrap();
        let want = fresh(c.delay_unit, (true, amount(true, 0.5)), FS).unwrap();
        for o in [-6, -3, 2, 3, 4] {
            assert_eq!(st.word(o), want.word(o), "c[{o}]");
        }
    }

    #[test]
    fn other_effects_and_organ_chains_keep_the_engine_path_and_it_is_on_by_default() {
        let engine = render(&mut chain(false, DelayFeedbackFx::Ensemble, false), 3000);
        let mut organ = chain(true, DelayFeedbackFx::Ensemble, false);
        organ.organ_unit = true;
        assert!(render(&mut organ, 3000) == engine);
        let vibe = render(&mut chain(false, DelayFeedbackFx::Vibe, false), 3000);
        assert!(render(&mut chain(true, DelayFeedbackFx::Vibe, false), 3000) == vibe);
        assert!(render(&mut chain(true, DelayFeedbackFx::Ensemble, false), 3000) != engine);
        assert!(LayerFxChain::new_native(FS).firmware_fx.delay_fb_ens);
    }

    #[test]
    fn a_reserved_stage_and_a_restart_render_like_a_new_chain() {
        let fresh = render(&mut chain(true, DelayFeedbackFx::Ensemble, false), 2000);
        let mut used = chain(true, DelayFeedbackFx::Ensemble, true);
        used.reserve_firmware_stages();
        assert!(used.delay_ens.stage.is_some());
        render(&mut used, 2000);
        let mut restarted = chain(true, DelayFeedbackFx::Ensemble, false);
        restarted.delay_ens = used.delay_ens;
        restarted.delay_ens.park();
        assert!(render(&mut restarted, 2000) == fresh);
    }
}
