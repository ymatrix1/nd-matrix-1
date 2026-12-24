//! All Sound Off for an organ layer.

use super::*;

impl OrganLayer {
    /// Releases every key and drops what would still ring: weight ramps, the Vox key timeline and
    /// output sections, the firmware key stages, key click, percussion, the formant filters and
    /// the rotary and scanner delay lines. Settings stay. No allocation.
    pub(crate) fn cut_voices(&mut self) {
        for note in 0..128u8 {
            self.note_off(note);
        }
        self.weight_state = WeightState::new(self.sample_rate, *self.active_drawbars());
        self.b3_weights.cut();
        self.vox_timeline.cut();
        self.vox.cut();
        if let Some(keys) = self.farfisa_keys.as_mut() {
            keys.release_all();
        }
        for stage in [&mut self.b3_bass, &mut self.b3_fw].into_iter().flatten() {
            stage.release_all();
        }
        self.farf_bp1_state = [0.0; 2];
        self.farf_bp2_state = [0.0; 2];
        self.click_env = 0.0;
        self.click_bp_state = [0.0; 2];
        self.percussion_env = 0.0;
        self.rotary_horn_buf.fill(0.0);
        self.rotary_drum_buf.fill(0.0);
        self.scanner_buffer.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_voices_releases_every_key_and_the_click() {
        let mut o = OrganLayer::new(48_000.0);
        o.note_on(60);
        o.note_on(64);
        o.cut_voices();
        assert_eq!(o.active_key_count, 0);
        assert_eq!(o.click_env, 0.0);
    }

    #[test]
    fn nothing_sounds_on_the_first_frame_after_the_cut() {
        use OrganModel::{Farfisa, Pipe1, Pipe2, Vox, B3};
        let sources = [
            ToneWheelSource::default(),
            ToneWheelSource::Vox,
            ToneWheelSource::FarfisaWheels,
        ];
        let mut failed = Vec::new();
        for model in [B3, Vox, Farfisa, Pipe1, Pipe2] {
            for source in sources {
                for weights in [WeightMode::default(), WeightMode::Firmware] {
                    let mut o = OrganLayer::new(48_000.0);
                    o.model = model;
                    o.tonewheel_source = source;
                    o.weight_mode = weights;
                    o.note_on(60);
                    let played = (0..4800).any(|_| o.render_frame() != [0.0; 2]);
                    assert!(played, "{model:?} {source:?} {weights:?} is silent");
                    o.cut_voices();
                    if (0..4800).any(|_| o.render_frame() != [0.0; 2]) {
                        failed.push((model, source, weights));
                    }
                }
            }
        }
        assert!(failed.is_empty(), "still sounding: {failed:?}");
    }
}
