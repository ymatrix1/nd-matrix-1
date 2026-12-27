//! The voicings of the pedal noise model: the default one, fitted to recordings of a Stage 4,
//! and two opt-in ones.

use super::event::{shape, Kind, Shape};
use super::{RUMBLE_BAND_HZ, RUMBLE_LEVEL, RUMBLE_T60_S, RUSTLE_BAND_HZ};

/// Which set of constants the model plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Voicing {
    /// The sound the owner chose by ear (D1424), the default until D1763.
    Classic,
    /// Opt-in fit to the Salamander Grand Piano V3 pedal recordings.
    Salamander,
    /// Fit to videos of a Stage 4: the damper pedal plays [`super::video`], the soft and
    /// sostenuto pedals, which the videos do not show, the classic model.
    #[default]
    Video,
}

/// Level and decay of the rumble after pedal down.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rumble {
    pub level: f32,
    pub t60_s: f32,
}

/// Noise bands that differ between the voicings, in Hz.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bands {
    pub rustle_hz: (f32, f32),
    pub rumble_hz: (f32, f32),
}

impl Voicing {
    pub(super) fn shape(self, kind: Kind) -> Shape {
        match self {
            Voicing::Classic | Voicing::Video => shape(kind),
            Voicing::Salamander => salamander_shape(kind),
        }
    }

    /// `true` when the felt and rumble noise get a second filter stage (12 dB per octave).
    pub(super) fn steep(self) -> bool {
        self == Voicing::Salamander
    }

    /// Share of the rumble power that is the same in both ears (`None`: independent).
    pub(super) fn rumble_common_share(self) -> Option<f32> {
        (self == Voicing::Salamander).then_some(SALAMANDER_RUMBLE_COMMON_SHARE)
    }

    pub(super) fn rumble(self) -> Rumble {
        match self {
            Voicing::Classic | Voicing::Video => Rumble {
                level: RUMBLE_LEVEL,
                t60_s: RUMBLE_T60_S,
            },
            Voicing::Salamander => Rumble {
                level: SALAMANDER_RUMBLE_LEVEL,
                t60_s: SALAMANDER_RUMBLE_T60_S,
            },
        }
    }

    pub(super) fn bands(self) -> Bands {
        match self {
            Voicing::Classic | Voicing::Video => Bands {
                rustle_hz: RUSTLE_BAND_HZ,
                rumble_hz: RUMBLE_BAND_HZ,
            },
            Voicing::Salamander => Bands {
                rustle_hz: SALAMANDER_RUSTLE_BAND_HZ,
                rumble_hz: SALAMANDER_RUMBLE_BAND_HZ,
            },
        }
    }
}

/// EMPIRICAL: the `SALAMANDER_*` constants are fitted to `pedalD1`/`D2` and `pedalU1`/`U2` of
/// Salamander Grand Piano V3 (Alexander Holm, CC BY 3.0) as its SFZ plays them; the compared
/// numbers and the fit error are in `docs/research/piano-pedal-noise-compare.md`. No audio of the
/// library is used or stored. A fast pedal is matched to the level of `D1` and `U1` against a
/// velocity-90 strike; that strike level is a third party's measurement, not reproduced here.
/// ASSUMED: the fit only measures the noise of the pedal model itself, not the string send.
const SALAMANDER_RUMBLE_LEVEL: f32 = 0.70;
const SALAMANDER_RUMBLE_T60_S: f32 = 27.0;
const SALAMANDER_RUMBLE_BAND_HZ: (f32, f32) = (30.0, 86.0);
const SALAMANDER_RUSTLE_BAND_HZ: (f32, f32) = (80.0, 630.0);
/// EMPIRICAL: set towards the left / right correlation of `pedalD1`/`D2` (0.57 to 0.65).
const SALAMANDER_RUMBLE_COMMON_SHARE: f32 = 0.6;

const SALAMANDER_DOWN: Shape = Shape {
    contact_s: 0.0057,
    knock: 0.11,
    knock_delay_s: 0.037,
    rustle: 0.72,
    rustle_rise_s: 0.052,
    rustle_hold_s: 0.021,
    rustle_tau_s: 0.040,
    click: 0.20,
    // ASSUMED: the default send, scaled down as far as the rest of pedal down (about -19 dB).
    strings: 0.11,
};

const SALAMANDER_UP: Shape = Shape {
    contact_s: 0.0047,
    knock: 0.057,
    knock_delay_s: 0.041,
    rustle: 1.0,
    rustle_rise_s: 0.175,
    rustle_hold_s: 0.117,
    rustle_tau_s: 0.070,
    click: 0.0018,
    strings: 0.0,
};

/// ASSUMED: the library has no soft or sostenuto pedal, so those keep their default shape at
/// about the level change of the damper pedal (-20 dB).
const SALAMANDER_OTHER_GAIN: f32 = 0.1;

fn salamander_shape(kind: Kind) -> Shape {
    match kind {
        Kind::DamperDown => SALAMANDER_DOWN,
        Kind::DamperUp => SALAMANDER_UP,
        Kind::SoftShift | Kind::Sostenuto => {
            let s = shape(kind);
            Shape {
                knock: s.knock * SALAMANDER_OTHER_GAIN,
                rustle: s.rustle * SALAMANDER_OTHER_GAIN,
                click: s.click * SALAMANDER_OTHER_GAIN,
                ..s
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_voicing_is_the_untouched_model() {
        assert_eq!(Voicing::default(), Voicing::Video);
        assert_eq!(Voicing::Classic.rumble().level, RUMBLE_LEVEL);
        assert_eq!(Voicing::Classic.rumble().t60_s, RUMBLE_T60_S);
        assert_eq!(Voicing::Classic.bands().rustle_hz, RUSTLE_BAND_HZ);
        assert_eq!(Voicing::Classic.bands().rumble_hz, RUMBLE_BAND_HZ);
        assert_eq!(Voicing::Classic.shape(Kind::DamperUp).rustle_hold_s, 0.0);
        assert!(!Voicing::Classic.steep());
        assert_eq!(Voicing::Classic.rumble_common_share(), None);
    }

    #[test]
    fn the_salamander_voicing_is_quieter_and_rings_longer() {
        let (d, s) = (Voicing::Classic, Voicing::Salamander);
        for kind in [
            Kind::DamperDown,
            Kind::DamperUp,
            Kind::SoftShift,
            Kind::Sostenuto,
        ] {
            assert!(s.shape(kind).knock < 0.2 * d.shape(kind).knock);
        }
        assert!(s.rumble().t60_s > 5.0 * d.rumble().t60_s);
        assert!(s.steep());
    }

    #[test]
    fn the_video_voicing_leaves_soft_and_sostenuto_classic() {
        let v = Voicing::Video;
        for kind in [Kind::SoftShift, Kind::Sostenuto] {
            assert_eq!(v.shape(kind).knock, Voicing::Classic.shape(kind).knock);
        }
        assert!(!v.steep());
        assert_eq!(v.rumble_common_share(), None);
        assert_eq!(v.bands().rustle_hz, RUSTLE_BAND_HZ);
    }
}
