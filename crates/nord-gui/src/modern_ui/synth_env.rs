//! Envelope values of one Synth layer beyond the A / D knobs: Mod release and the two velocity
//! settings (manual p.33).

use nord_core::cbin::SynthLayerDecoded;

/// Envelope values of one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthEnv {
    /// Oscillator (Mod) envelope release in seconds.
    pub mod_rel: f32,
    /// Velocity scales the oscillator envelope amount.
    pub mod_velocity: bool,
    /// Amp velocity setting `0..=3`, `0` off.
    pub amp_velocity: u8,
}

impl Default for SynthEnv {
    /// The engine's values of an untouched layer (`SynthLayer::new`).
    fn default() -> Self {
        Self {
            mod_rel: 0.25,
            mod_velocity: false,
            amp_velocity: 3,
        }
    }
}

impl SynthEnv {
    /// The values a loaded program stores for one layer.
    pub fn from_decoded(l: &SynthLayerDecoded) -> Self {
        Self {
            mod_rel: (l.osc_env_release_ms / 1000.0).clamp(0.0005, 60.0),
            mod_velocity: l.osc_env_velocity,
            amp_velocity: l.amp_velocity.min(3),
        }
    }

    /// The engine's `0..=1` amp velocity of a setting (the law a program load uses).
    pub fn amp_velocity_amount(setting: u8) -> f32 {
        f32::from(setting.min(3)) / 3.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::synth::SynthLayer;

    #[test]
    fn the_default_is_the_untouched_engine_layer() {
        let l = SynthLayer::new(48_000.0);
        let d = SynthEnv::default();
        assert_eq!(d.mod_rel, l.osc_env_release_sec);
        assert_eq!(d.mod_velocity, l.osc_env_velocity);
        assert_eq!(
            SynthEnv::amp_velocity_amount(d.amp_velocity),
            l.amp_velocity
        );
    }

    #[test]
    fn a_program_shows_its_release_and_velocity_settings() {
        let l = SynthLayerDecoded {
            osc_env_release_ms: 1500.0,
            osc_env_velocity: true,
            amp_velocity: 1,
            ..Default::default()
        };
        let e = SynthEnv::from_decoded(&l);
        assert_eq!((e.mod_rel, e.mod_velocity, e.amp_velocity), (1.5, true, 1));
    }
}
