//! All Sound Off for a synth layer.

use super::*;

impl SynthLayer {
    /// Stops every voice at once and forgets the held keys, the KB Hold latch and the arpeggio
    /// notes. No allocation.
    pub(crate) fn cut_voices(&mut self) {
        for v in &mut self.voices {
            v.active = false;
            v.gate = false;
        }
        self.held_keys = [false; 128];
        self.perf.phys_keys = [false; 128];
        self.perf.hold_latched = false;
        self.arp_active_notes = [None; MAX_SYNTH_VOICES];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_voices_silences_the_layer_at_once() {
        let mut s = SynthLayer::new(48_000.0);
        s.release_sec = 4.0;
        s.note_on(60, 100);
        s.render_frame();
        s.cut_voices();
        assert!(s.voices.iter().all(|v| !v.active));
        assert!(s.held_keys.iter().all(|&held| !held));
    }
}
