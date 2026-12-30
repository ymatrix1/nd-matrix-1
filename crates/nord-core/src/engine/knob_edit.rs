//! The synth Cutoff and Osc Ctrl knobs against a loaded program's morphs.
//!
//! The generator rewrites the morphed fields from the morph base on every frame while the program
//! assigns a depth, so an edit has to become the base too. The other synth slots pick live edits up
//! themselves (`synth_morph.rs`): Cutoff is outside that set, and Osc Ctrl is watched on
//! `supersaw_detune` only, while the knob writes the pulse width or FM amount in those modes. The
//! FX knobs are `fx/knob_edit.rs`.

use super::*;

impl Stage4Engine {
    /// Makes the current cutoff of Synth layer `layer` (`0..=2`) the base of its morph.
    pub fn rebase_cutoff_morph(&mut self, layer: usize) {
        let hz = match layer {
            0 => self.synth_a.cutoff_hz,
            1 => self.synth_b.cutoff_hz,
            2 => self.synth_c.cutoff_hz,
            _ => return,
        };
        self.synth_cutoff_morph[layer].base = crate::cbin::cutoff_hz_to_norm(hz);
    }

    /// GROUP Filter: gives layer `dst` the Cutoff knob of `src`. A morphed source field already
    /// holds its depths, so its base is the knob.
    pub fn copy_cutoff_morph_base(&mut self, src: usize, dst: usize) {
        if src > 2 || dst > 2 {
            return;
        }
        let m = self.synth_cutoff_morph[src];
        if [m.delta_wheel, m.delta_pedal, m.delta_aftertouch]
            .iter()
            .any(|d| d.abs() > 1e-5)
        {
            self.synth_cutoff_morph[dst].base = m.base;
        } else {
            self.rebase_cutoff_morph(dst);
        }
    }

    /// Makes `v` (`0..=1`) the base of the Osc Ctrl morph of Synth layer `layer` (`0..=2`).
    pub fn rebase_osc_ctrl_morph(&mut self, layer: usize, v: f32) {
        if let Some(m) = self.synth_morph.get_mut(layer) {
            m.osc_ctrl.base = v.clamp(0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_cutoff_survives_the_morph() {
        let mut e = Stage4Engine::new(48_000.0);
        e.synth_cutoff_morph[1].delta_wheel = 0.3;
        e.synth_b.cutoff_hz = 4000.0;
        e.rebase_cutoff_morph(1);
        e.render_frame();
        assert!((e.synth_b.cutoff_hz / 4000.0 - 1.0).abs() < 0.05);
        e.rebase_cutoff_morph(9);
    }

    #[test]
    fn an_edited_osc_ctrl_survives_the_morph_on_a_pulse() {
        let mut e = Stage4Engine::new(48_000.0);
        e.synth_a.waveform = crate::synth::VaWaveform::Pulse;
        e.synth_morph[0].osc_ctrl.delta_wheel = 0.3;
        e.render_frame();
        e.synth_a.pulse_width = 0.1;
        e.rebase_osc_ctrl_morph(0, 0.8);
        e.render_frame();
        let mut want = crate::synth::SynthLayer::new(48_000.0);
        want.waveform = crate::synth::VaWaveform::Pulse;
        crate::synth_params::set_osc_ctrl(&mut want, 0.8, e.synth_morph[0].pulse_base);
        assert_eq!(e.synth_a.pulse_width, want.pulse_width);
        e.rebase_osc_ctrl_morph(9, 0.5);
    }

    #[test]
    fn a_group_copy_takes_the_knob_of_a_morphed_source() {
        let mut e = Stage4Engine::new(48_000.0);
        e.synth_cutoff_morph[0].base = 0.4;
        e.synth_cutoff_morph[0].delta_wheel = 0.3;
        e.synth_a.cutoff_hz = 9000.0;
        e.copy_cutoff_morph_base(0, 2);
        assert_eq!(
            e.synth_cutoff_morph[2].base, 0.4,
            "the depth is not added twice"
        );
        e.synth_b.cutoff_hz = 500.0;
        e.copy_cutoff_morph_base(1, 2);
        let want = crate::cbin::cutoff_hz_to_norm(e.synth_c.cutoff_hz);
        assert_eq!(e.synth_cutoff_morph[2].base, want);
        e.copy_cutoff_morph_base(3, 0);
    }

    #[test]
    fn the_mod1_amount_cc_survives_the_morph() {
        let mut e = Stage4Engine::new(48_000.0);
        e.global_midi_channel = Some(0);
        e.fx_chains[2].morph.mod1_amount.delta_wheel = 0.3;
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller: cc::MOD1_AMOUNT,
            value: 127,
        });
        e.fx_chains[2].apply_morph(&Default::default());
        assert_eq!(e.fx_chains[2].mod1_amount, 1.0);
    }
}
