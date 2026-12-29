//! Palladium key-click: noise burst through a 2-pole bandpass.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.4. Constants are ASSUMED (TD-04): the firmware B3
//! key-down is a burst of weight words with no noise generator (`docs/research/organ-bleed-click.md`),
//! so only a recording of the instrument can set this burst.

use super::{OrganLayer, OrganModel, ToneWheelSource};
use std::f32::consts::TAU;

impl OrganLayer {
    /// Whether a key event starts the burst below. Not on an active B3 processor stage: the
    /// stage makes the firmware's own key transient and the firmware has no noise source
    /// (D1619).
    pub(super) fn synthetic_click_on(&self) -> bool {
        self.key_click_enabled && !self.b3_fw_active() && !self.pipe_bank_click_off()
    }

    /// `true` on a Pipe layer that plays the firmware bank with the burst switched off: the ARM
    /// sends weight words for a key and sets up no noise source
    /// (`docs/research/pipe-key-click.md`).
    fn pipe_bank_click_off(&self) -> bool {
        !self.pipe_synthetic_click
            && matches!(self.model, OrganModel::Pipe1 | OrganModel::Pipe2)
            && self.effective_tone_source() == ToneWheelSource::Firmware
    }

    /// Synthesizes palladium contact-bounce key-click impulses through a resonant bandpass filter.
    pub(super) fn process_key_click(&mut self, inv_fs: f32) -> f32 {
        if self.click_env < 1e-6 && self.click_bp_state[0].abs() < 1e-6 {
            self.click_env = 0.0;
            return 0.0;
        }
        // Deterministic zero-alloc xorshift32 noise
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        let white = ((x as i32) as f32) * (1.0 / i32::MAX as f32);

        let center_hz = match self.model {
            OrganModel::Pipe1 | OrganModel::Pipe2 => 2400.0,
            _ => 1800.0,
        };
        let w = (TAU * center_hz * inv_fs).clamp(0.02, 0.55);
        let q_damp = 0.45;
        // the firmware wheel law owns Click Level High (no louder burst there, D500)
        let level = if self.b3_wheel_law_active() {
            1.0
        } else {
            self.globals.click_scale
        };
        // The B3 weight path's transient is the firmware's weight step (D1979), so no noise goes
        // in; the envelope still runs, which keeps the layer awake as long as before.
        let excite = if self.b3_weights_active() && !self.b3_synthetic_click {
            0.0
        } else {
            white * self.click_env * level
        };
        // 2-pole State-Variable Bandpass filter (zero DC offset)
        let hp = excite - self.click_bp_state[1] - q_damp * self.click_bp_state[0];
        let bp = self.click_bp_state[0] + w * hp;
        let lp = self.click_bp_state[1] + w * bp;
        self.click_bp_state[0] = bp;
        self.click_bp_state[1] = lp;

        self.click_env *= (-inv_fs / 0.0025).exp();
        bp * 0.85
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_b3_key_transient_is_the_weight_step_and_the_old_burst_is_an_opt_out() {
        // bus of ones: the output is the sum of the wheel weights, so the ramp shows directly
        let first_over_settled = |synthetic: bool, click: bool| {
            let mut o = OrganLayer::new(48_000.0);
            o.b3_synthetic_click = synthetic;
            o.key_click_enabled = click;
            o.percussion_enabled = false;
            o.note_on(60);
            let bus = [1.0; crate::organ::types::NUM_TONEWHEELS];
            let first = o.sum_b3_weights(&bus);
            let settled = (0..512).map(|_| o.sum_b3_weights(&bus)).last().unwrap();
            assert!(settled > 0.0);
            first / settled
        };
        assert!((first_over_settled(false, true) - 1.0).abs() < 1e-6, "step");
        assert!(first_over_settled(true, true) < 0.05, "old burst: ramp");
        assert!(first_over_settled(false, false) < 0.05, "click off: ramp");

        let noise = |synthetic: bool| {
            let mut o = OrganLayer::new(48_000.0);
            o.b3_synthetic_click = synthetic;
            o.note_on(60);
            (0..256)
                .map(|_| o.process_key_click(1.0 / 48_000.0).abs())
                .sum::<f32>()
        };
        assert_eq!(noise(false), 0.0);
        assert!(noise(true) > 0.0);
    }

    #[test]
    fn key_click_bandpass_has_energy_and_zero_dc() {
        let mut o = OrganLayer::new(48_000.0);
        o.drawbars = [0; 9];
        o.percussion_enabled = false;
        o.rotary_enabled = false;
        o.b3_synthetic_click = true;
        o.note_on(60);
        let (mut mean, mut energy) = (0.0f32, 0.0f32);
        for _ in 0..512 {
            let [l, _] = o.render_frame();
            assert!(l.is_finite());
            mean += l;
            energy += l * l;
        }
        assert!(energy > 1e-5, "key-click must produce transient energy");
        assert!((mean / 512.0).abs() < 5e-3, "mean={}", mean / 512.0);
    }

    #[test]
    fn key_click_is_silent_when_idle_and_pipe_model_uses_higher_band() {
        let mut o = OrganLayer::new(48_000.0);
        assert_eq!(o.process_key_click(1.0 / 48_000.0), 0.0);
        o.model = OrganModel::Pipe1;
        o.click_env = 0.25;
        let y: f32 = (0..64)
            .map(|_| o.process_key_click(1.0 / 48_000.0).abs())
            .sum();
        assert!(y > 0.0);
    }

    #[test]
    fn the_pipe_burst_drops_only_on_a_pipe_bank_layer_with_the_switch() {
        let mut o = OrganLayer::new(48_000.0);
        o.model = OrganModel::Pipe2;
        o.tonewheel_source = ToneWheelSource::Firmware;
        assert!(o.synthetic_click_on(), "the default keeps it");
        o.pipe_synthetic_click = false;
        assert!(!o.synthetic_click_on());
        o.tonewheel_source = ToneWheelSource::Legacy;
        assert!(o.synthetic_click_on(), "the float model keeps it");
        o.tonewheel_source = ToneWheelSource::Firmware;
        o.model = OrganModel::B3;
        assert!(o.synthetic_click_on(), "other models keep it");
    }
}
