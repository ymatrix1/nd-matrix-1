//! The per-voice peaking EQ of a `SAMPLES` voice (PNO core 2 of the firmware).
//!
//! One Chamberlin state variable band per voice whose band output is added to the dry signal. The
//! curve comes from the sample's `\0sty` chunk ([`crate::cbin::SampleEqCurve`]), the coefficient
//! rows from the user's own OS update file ([`tables`], D128). Research:
//! `docs/research/fx-swept-bank-eq.md`, `docs/research/fx-swept-bank-law.md`.
//!
//! | Step | Where |
//! |---|---|
//! | Coefficients of one key and velocity | [`law`] (note-on, no allocation) |
//! | The band, per sample | [`VoiceEq`] |

mod law;
mod tables;
mod voice;

pub(crate) use law::weight as velocity_weight;
pub(crate) use tables::sample_eq_status_of;
pub use tables::{sample_eq_status, SampleEqTables};
pub(crate) use voice::{VoiceEq, FRAME_RATE};

use super::SynthLayer;

impl SynthLayer {
    /// Switches the firmware's per-voice sample EQ. Reads the OS update file named by
    /// `NS4_WAVE_TABLES` (set-up time only); without one samples play without the band (D22).
    pub fn set_sample_voice_eq(&mut self, on: bool) {
        self.sample_eq = if on {
            tables::from_env().ok().flatten()
        } else {
            None
        };
    }

    /// Whether the band is loaded.
    pub fn sample_voice_eq_loaded(&self) -> bool {
        self.sample_eq.is_some()
    }

    /// Carries the switch over a layer re-initialisation.
    pub(super) fn keep_sample_voice_eq(&mut self, old: &Self) {
        self.sample_eq.clone_from(&old.sample_eq);
    }

    /// The band of a new `SAMPLES` voice of `note`.
    pub(super) fn sample_voice_eq(&self, note: i32, velocity: u8) -> Option<VoiceEq> {
        let tables = self.sample_eq.as_deref()?;
        if !self.sample_eq_band_enabled() {
            return None;
        }
        let style = self.sample_sound.as_ref()?.style.as_ref()?;
        VoiceEq::new(
            tables,
            &style.eq,
            note,
            super::key_velocity::key_velocity_g(velocity.min(127)),
            self.sample_dynamics.no_dyn_word(),
            self.sample_rate,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_loads_nothing_when_off_and_survives_a_layer_init() {
        let mut layer = SynthLayer::new(48_000.0);
        layer.set_sample_voice_eq(false);
        assert!(!layer.sample_voice_eq_loaded());
        layer.sample_eq = Some(std::sync::Arc::new(SampleEqTables::synthetic()));
        let mut fresh = SynthLayer::new(48_000.0);
        fresh.keep_sample_voice_eq(&layer);
        assert!(fresh.sample_voice_eq_loaded());
        assert!(fresh.sample_voice_eq(60, 100).is_none(), "no sample");
    }
}
