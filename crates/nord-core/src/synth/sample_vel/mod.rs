//! The velocity low-pass of a `SAMPLES` voice (PNO core 2 of the firmware).
//!
//! The sample's `\0sty` chunk says how many one pole sections a voice gets
//! ([`crate::cbin::SampleVelFilter`]) and where their cutoff starts per key; the key velocity moves
//! it toward the open end. The coefficient table is read from the user's own OS update file
//! ([`tables`], D128). Research: `docs/research/sample-vel-filter.md`.
//!
//! | Step | Where |
//! |---|---|
//! | Table position of one key and velocity | [`law`] (note-on, no allocation) |
//! | The sections, per sample | [`VoiceVelFilter`] |

mod law;
mod tables;
mod voice;

pub(crate) use tables::sample_vel_status_of;
pub use tables::{sample_vel_status, SampleVelTable};
pub(crate) use voice::{VelState, VoiceVelFilter};

use super::SynthLayer;

impl SynthLayer {
    /// Switches the firmware's velocity low-pass of samples. Reads the OS update file named by
    /// `NS4_WAVE_TABLES` (set-up time only); without one samples play without it (D22).
    pub fn set_sample_vel_filter(&mut self, on: bool) {
        self.sample_vel = if on {
            tables::from_env().ok().flatten()
        } else {
            None
        };
    }

    /// Whether the table is loaded.
    pub fn sample_vel_filter_loaded(&self) -> bool {
        self.sample_vel.is_some()
    }

    /// Carries the switch over a layer re-initialisation.
    pub(super) fn keep_sample_vel_filter(&mut self, old: &Self) {
        self.sample_vel.clone_from(&old.sample_vel);
    }

    /// The low-pass of a new `SAMPLES` voice of `note`.
    pub(super) fn sample_voice_vel_filter(
        &self,
        note: i32,
        velocity: u8,
    ) -> Option<VoiceVelFilter> {
        let table = self.sample_vel.as_deref()?;
        let style = self.sample_sound.as_ref()?.style.as_ref()?;
        VoiceVelFilter::new(
            table,
            &style.vel_filter,
            note,
            super::key_velocity::key_velocity_g(velocity.min(127)),
            self.sample_dynamics.no_dyn_word(),
            self.sample_rate,
        )
    }

    /// Whether the DSP runs the loaded sample's peaking band. Always true with the low-pass switch
    /// off, so that `off` renders as before the switch existed.
    pub(super) fn sample_eq_band_enabled(&self) -> bool {
        self.sample_vel.is_none()
            || self
                .sample_sound
                .as_ref()
                .and_then(|s| s.style.as_ref())
                .is_none_or(|s| s.vel_filter.eq_band())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_loads_nothing_when_off_and_survives_a_layer_init() {
        let mut layer = SynthLayer::new(48_000.0);
        layer.set_sample_vel_filter(false);
        assert!(!layer.sample_vel_filter_loaded() && layer.sample_eq_band_enabled());
        layer.sample_vel = Some(std::sync::Arc::new(SampleVelTable::synthetic()));
        let mut fresh = SynthLayer::new(48_000.0);
        fresh.keep_sample_vel_filter(&layer);
        assert!(fresh.sample_vel_filter_loaded());
        assert!(
            fresh.sample_voice_vel_filter(60, 100).is_none(),
            "no sample"
        );
        assert!(fresh.sample_eq_band_enabled(), "no sample");
    }
}
