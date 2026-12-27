//! VOICE, GLIDE and UNISON of one Synth layer (manual p.34-35).

use nord_core::cbin::SynthLayerDecoded;
use nord_core::synth_params::GLIDE_MAX_SEC_PER_OCTAVE;

/// Engine glide time (seconds per octave) of the Glide knob `0..=10`, the law a program load uses
/// (`synth_params.rs`, ASSUMED there).
pub(super) fn glide_secs(knob: f32) -> f32 {
    let x = (knob / 10.0).clamp(0.0, 1.0);
    x * x * GLIDE_MAX_SEC_PER_OCTAVE
}

/// Voice values of one layer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SynthVoiceView {
    /// `0` poly, `1` mono, `2` legato.
    pub mode: u8,
    /// Glide knob `0..=10`.
    pub glide: f32,
    /// Unison `0..=3`, `0` off.
    pub unison: u8,
}

impl SynthVoiceView {
    /// The values a loaded program stores for one layer.
    pub fn from_decoded(l: &SynthLayerDecoded) -> Self {
        Self {
            mode: if l.legato { 2 } else { u8::from(l.mono) },
            glide: l.glide.clamp(0.0, 10.0),
            unison: l.unison.min(3),
        }
    }

    /// The knob that gives `secs` per octave, for a host readback.
    pub fn glide_knob(secs: f32) -> f32 {
        (secs / GLIDE_MAX_SEC_PER_OCTAVE).clamp(0.0, 1.0).sqrt() * 10.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::synth::SynthLayer;

    #[test]
    fn the_default_is_the_untouched_engine_layer() {
        let l = SynthLayer::new(48_000.0);
        let d = SynthVoiceView::default();
        assert_eq!((d.mode, d.unison), (0, l.unison));
        assert!(!l.mono && !l.legato);
        assert_eq!(glide_secs(d.glide), l.glide_sec);
    }

    #[test]
    fn a_program_shows_its_voice_mode_glide_and_unison() {
        let l = SynthLayerDecoded {
            mono: true,
            legato: true,
            glide: 5.0,
            unison: 2,
            ..Default::default()
        };
        let v = SynthVoiceView::from_decoded(&l);
        assert_eq!((v.mode, v.glide, v.unison), (2, 5.0, 2));
        let mono = SynthLayerDecoded { legato: false, ..l };
        assert_eq!(SynthVoiceView::from_decoded(&mono).mode, 1);
    }

    #[test]
    fn the_glide_knob_round_trips_and_matches_the_load_law() {
        assert_eq!(glide_secs(10.0), GLIDE_MAX_SEC_PER_OCTAVE);
        let back = SynthVoiceView::glide_knob(glide_secs(3.0));
        assert!((back - 3.0).abs() < 1e-5, "{back}");
    }
}
