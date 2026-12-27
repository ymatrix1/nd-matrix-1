//! Sample preset of a layer (manual p.29): a normal sample load resets the Amp envelope and
//! velocity, opens the filter, silences the LFO and sets the vibrato rate. KEEP EDITS (Waveform
//! held while turning CAT / SAMPLE) skips it. The Amp and vibrato values are the sample's own
//! `\0sty` words (`nord_core::synth::SamplePreset`, EMPIRICAL); a sample without them takes the
//! `ASSUMED` fallback. The preset is applied when the sample has been decoded, so it belongs to the
//! layer the load went into whichever way it was started (dial, Program list, drawer); the engine
//! receives ordinary parameter edits.

use super::{SynthLayerUi, SynthUi};
use crate::audio::{SynthEdit, SynthParam, SynthTarget};
use nord_core::cbin::SampleStyle;
use nord_core::synth::sample_preset::{self as preset, SamplePreset};

impl SynthLayerUi {
    /// Writes the sample preset into the panel copy.
    pub fn apply_sample_preset(&mut self, p: &SamplePreset) {
        self.amp_env.attack = p.attack_sec;
        self.amp_env.decay = p.decay_sec;
        self.amp_env.release = p.release_sec;
        self.amp_vel = p.amp_velocity_setting;
        self.cutoff_hz = preset::PRESET_CUTOFF_HZ;
        self.resonance = 0.0;
        self.drive = 0;
        self.kb_track = 0;
        self.filter_env_amt = 0.0;
        self.filter_vel = false;
        self.lfo_amt = 0.0;
        self.vib_rate = p.vibrato_rate_hz;
    }
}

impl SynthUi {
    /// Applies the preset of `style` (`None`: the `ASSUMED` fallback) to layer `layer` only (never
    /// GROUP / SECTION EDIT: the preset belongs to the layer the sample went into) and queues the
    /// engine edits.
    pub(crate) fn apply_sample_preset(&mut self, layer: usize, style: Option<&SampleStyle>) {
        let layer = layer.min(2);
        let p = SamplePreset::resolve(style);
        self.layers[layer].apply_sample_preset(&p);
        let l = self.layers[layer].clone();
        let target = SynthTarget::Layer(layer as u8);
        for param in [
            SynthParam::AmpAttack(l.amp_env.attack),
            SynthParam::AmpDecay(l.amp_env.decay),
            SynthParam::AmpRelease(l.amp_env.release),
            SynthParam::AmpVelocity(p.amp_velocity()),
            SynthParam::Cutoff(l.cutoff_hz),
            SynthParam::Resonance(l.resonance),
            SynthParam::FilterDrive(l.drive_value()),
            SynthParam::KbTrack(l.kb_track),
            SynthParam::FilterEnvAmount(l.filter_env_amt),
            SynthParam::FilterEnvVelocity(0.0),
            SynthParam::LfoAmount(l.lfo_amt),
            SynthParam::VibratoRate(l.vib_rate),
            // last: a cutoff or type edit turns the filter on, the preset leaves it Off (p.29)
            SynthParam::FilterOn(false),
        ] {
            self.out.push(SynthEdit::Param(target, param));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_preset_sets_the_focused_layer_and_queues_it() {
        let mut s = SynthUi::new();
        s.layers[1].resonance = 0.5;
        s.apply_sample_preset(1, None);
        assert_eq!(s.layers[1].resonance, 0.0);
        let sent = s.take_edits();
        assert!(sent
            .iter()
            .all(|e| matches!(e, SynthEdit::Param(SynthTarget::Layer(1), _))));
        assert!(
            matches!(
                sent.last(),
                Some(SynthEdit::Param(_, SynthParam::FilterOn(false)))
            ),
            "a later cutoff edit would turn the filter on again"
        );
    }

    #[test]
    fn a_styled_load_reaches_its_own_layer_only() {
        let style = SampleStyle {
            eq: Default::default(),
            string_release: None,
            vel_filter: Default::default(),
            amp_velocity: 1,
            release_knob: 100,
            vibrato_rate_raw: 64,
        };
        let want = SamplePreset::resolve(Some(&style));
        assert_ne!(want, SamplePreset::resolve(None), "the style must show");
        let mut s = SynthUi::new();
        s.section_edit = true;
        for l in &mut s.layers {
            l.resonance = 0.5;
        }
        s.apply_sample_preset(1, Some(&style));
        let l = &s.layers[1];
        assert_eq!(
            (l.amp_env.release, l.amp_vel, l.vib_rate, l.resonance),
            (
                want.release_sec,
                want.amp_velocity_setting,
                want.vibrato_rate_hz,
                0.0
            )
        );
        assert_eq!((s.layers[0].resonance, s.layers[2].resonance), (0.5, 0.5));
        let sent = s.take_edits();
        assert!(sent
            .iter()
            .all(|e| matches!(e, SynthEdit::Param(SynthTarget::Layer(1), _))));
        assert!(sent.contains(&SynthEdit::Param(
            SynthTarget::Layer(1),
            SynthParam::AmpRelease(want.release_sec)
        )));
    }
}
