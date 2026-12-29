//! SOUND INIT (Shift+Waveform, manual p.37): every synth parameter returns to its
//! `SynthLayer::new` default except the Synth Mode and the selected waveform / sample. Run options
//! are not parameters: they stay, as on Layer Init (`run_switches.rs`).

use super::*;

impl SynthLayer {
    /// Records the filter switches of the program just loaded.
    pub(crate) fn mark_filter_loaded(&mut self) {
        self.loaded_filter = Some((self.filter_model, self.filter_on, self.filter_raw3));
    }

    /// Filter model, ON and LP+HP of the loaded program, for a host switch that goes back to
    /// following it. `None` for a layer no program was loaded into.
    pub fn loaded_filter(&self) -> Option<(FilterModel, bool, bool)> {
        self.loaded_filter
    }

    /// The panel picks a filter type: it also leaves the LP+HP type of a loaded program, which
    /// `filter_raw3` selects whatever `filter_model` says.
    pub fn select_filter_model(&mut self, model: FilterModel) {
        self.filter_model = model;
        self.filter_raw3 = false;
    }

    /// Resets all parameters except the oscillator mode, waveform, wavetable and loaded sample.
    /// Sounding notes are dropped. Control thread only (rebuilds the layer).
    ///
    /// ASSUMED: "sample preset values" (timbre, envelope presets) are plain layer fields and so are
    /// reset with the rest; the manual (p.37) says they return to their defaults.
    pub fn sound_init(&mut self) {
        let sample = self.sample_sound.take();
        let fresh = Self::new(self.sample_rate);
        let old = std::mem::replace(self, fresh);
        self.keep_run_switches(&old);
        self.keep_fw_lfo_state(&old);
        self.osc_mode = old.osc_mode;
        self.waveform = old.waveform;
        self.wavetable_index = old.wavetable_index;
        self.fw_fm_program = old.fw_fm_program;
        self.sample_sound = sample;
        // the selected wave's firmware identity, with its fixed pulse width
        self.pure_wave = old.pure_wave;
        self.pure_pulse_width = old.pure_pulse_width;
        if let Some(width) = old.pure_pulse_width {
            self.pulse_width = width;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_filter_type_leaves_lp_hp() {
        let mut s = SynthLayer::new(48_000.0);
        s.filter_raw3 = true;
        s.select_filter_model(FilterModel::HighPass);
        assert_eq!(
            (s.filter_model, s.filter_raw3),
            (FilterModel::HighPass, false)
        );
    }

    #[test]
    fn keeps_the_run_switches_and_the_selected_firmware_wave() {
        let mut s = SynthLayer::new(48_000.0);
        s.fw_pure_waves = true;
        s.waveform = VaWaveform::Pulse;
        s.pure_wave = PureWave::from_category_wave(0, 4);
        s.pure_pulse_width = Some(0.33);
        s.sound_init();
        assert!(s.fw_pure_waves);
        assert_eq!(s.pure_wave, PureWave::from_category_wave(0, 4));
        assert_eq!((s.pure_pulse_width, s.pulse_width), (Some(0.33), 0.33));
    }

    #[test]
    fn keeps_the_selected_fm_wave() {
        let mut s = SynthLayer::new(48_000.0);
        s.fw_fm_program = crate::synth::FmProgram::select(2, 2, 40);
        s.sound_init();
        assert_eq!(s.fw_fm_program.map(|p| p.selection()), Some((2, 2, 40)));
    }

    #[test]
    fn keeps_mode_and_waveform_resets_the_rest() {
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Fm;
        s.waveform = VaWaveform::Triangle;
        s.cutoff_hz = 321.0;
        s.arp_mode = ArpMode::Up;
        s.perf.zigzag = true;
        s.set_step_gate(1, 8);
        s.note_on(60, 100);
        s.sound_init();
        let fresh = SynthLayer::new(48_000.0);
        assert_eq!(s.osc_mode, SynthOscMode::Fm);
        assert_eq!(s.waveform, VaWaveform::Triangle);
        assert_eq!(s.cutoff_hz, fresh.cutoff_hz);
        assert_eq!(s.arp_mode, ArpMode::Off);
        assert!(!s.perf.zigzag);
        assert_eq!(s.perf.custom, fresh.perf.custom);
        assert_eq!(s.render_frame(), [0.0, 0.0]);
    }

    #[test]
    fn keeps_the_ladder_envelope_law_switch() {
        let mut s = SynthLayer::new(48_000.0);
        s.fw_env_law_ladder = true;
        s.sound_init();
        assert!(s.fw_env_law_ladder);
    }
}
