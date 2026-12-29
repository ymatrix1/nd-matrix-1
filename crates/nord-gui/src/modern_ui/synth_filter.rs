//! Filter values of one Synth layer the bay shows below the filter knobs (manual p.31-33): filter
//! envelope amount, envelope knobs, velocity and keyboard tracking.

use nord_core::cbin::{
    SynthLayerDecoded, ENV_ATTACK_MS_TABLE, ENV_DECAY_MS_TABLE, ENV_RELEASE_MS_TABLE,
};

/// Envelope stages in knob order: attack, decay, release.
const TABLES: [&[f32; 128]; 3] = [
    &ENV_ATTACK_MS_TABLE,
    &ENV_DECAY_MS_TABLE,
    &ENV_RELEASE_MS_TABLE,
];

/// Knob whose displayed time is nearest to `ms` (in log).
fn knob_for(stage: usize, ms: f32) -> u8 {
    let table = TABLES[stage];
    let want = ms.max(table[0]).ln();
    let distance = |k: &u8| (table[usize::from(*k)].ln() - want).abs();
    (0..128u8)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .unwrap_or(0)
}

/// The time of `knob` in seconds, the value the engine edit takes.
pub(super) fn knob_secs(stage: usize, knob: u8) -> f32 {
    TABLES[stage][usize::from(knob.min(127))] / 1000.0
}

/// The knob readout: the instrument's displayed time, `Hold` at the top of Decay.
pub(super) fn knob_label(stage: usize, knob: u8) -> String {
    if stage == 1 && knob >= 127 {
        return "Hold".to_owned();
    }
    let ms = TABLES[stage][usize::from(knob.min(127))];
    if ms < 1000.0 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms / 1000.0)
    }
}

/// Filter values of one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthFilter {
    /// Filter envelope amount `0..=1`.
    pub env_amt: f32,
    /// Filter envelope knobs `0..=127`: attack, decay, release.
    pub env_knobs: [u8; 3],
    pub velocity: bool,
    /// KBD TRK `0..=3`: off, 1/3, 2/3, 1.
    pub kb_track: u8,
    /// Filter ON button.
    pub on: bool,
    /// The LP+HP type, which the five type chips do not name.
    pub lp_hp: bool,
}

impl Default for SynthFilter {
    /// The engine's values of an untouched layer (`SynthLayer::new`: 5 ms, 300 ms, 250 ms).
    fn default() -> Self {
        Self {
            env_amt: 0.0,
            env_knobs: [knob_for(0, 5.0), knob_for(1, 300.0), knob_for(2, 250.0)],
            velocity: false,
            kb_track: 0,
            on: true,
            lp_hp: false,
        }
    }
}

impl SynthFilter {
    /// The knob of `stage` (0 attack, 1 decay, 2 release) nearest to `secs`.
    pub fn knob_for_secs(stage: usize, secs: f32) -> u8 {
        knob_for(stage.min(2), secs * 1000.0)
    }

    /// Moves the knob of `stage` (0 attack, 1 decay, 2 release) to the step nearest `secs`, for a
    /// host readback. The tables repeat some times, so a knob that already shows that time stays:
    /// going back to the first step of the pair would stop a slow drag there.
    pub fn follow_secs(&mut self, stage: usize, secs: f32) {
        let stage = stage.min(2);
        let nearest = Self::knob_for_secs(stage, secs);
        let knob = &mut self.env_knobs[stage];
        if TABLES[stage][usize::from(nearest)] != TABLES[stage][usize::from((*knob).min(127))] {
            *knob = nearest;
        }
    }

    /// The values a loaded program stores for one layer.
    pub fn from_decoded(l: &SynthLayerDecoded) -> Self {
        let env_knobs = match l.knobs {
            Some(k) => [k.filter.attack, k.filter.decay, k.filter.release],
            None => [
                knob_for(0, l.filter_env_attack_ms),
                knob_for(1, l.filter_env_decay_ms),
                knob_for(2, l.filter_env_release_ms),
            ],
        };
        Self {
            env_amt: l.filter_env_amount.clamp(0.0, 1.0),
            env_knobs,
            velocity: l.filter_velocity,
            kb_track: l.kb_track.min(3),
            on: l.filter_on,
            lp_hp: l.raw.is_some_and(|r| r.filter_type == 3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::synth::{EnvKnobs, StripKnobs, SynthLayer};

    #[test]
    fn the_default_is_the_untouched_engine_layer() {
        let l = SynthLayer::new(48_000.0);
        let d = SynthFilter::default();
        assert_eq!(d.env_amt, l.filter_env_amount);
        assert_eq!(d.kb_track, l.kb_track);
        assert_eq!(d.velocity, l.filter_env_vel_amount > 0.0);
        assert_eq!((d.on, d.lp_hp), (l.filter_on, l.filter_raw3));
        let secs = [
            l.filter_env_attack_sec,
            l.filter_env_decay_sec,
            l.filter_env_release_sec,
        ];
        for (stage, sec) in secs.into_iter().enumerate() {
            let shown = knob_secs(stage, d.env_knobs[stage]);
            // the nearest of the 128 displayed times (the attack has 4.7 and 5.5 ms)
            assert!(
                (shown / sec - 1.0).abs() < 0.1,
                "{stage}: {shown} for {sec}"
            );
        }
    }

    #[test]
    fn a_program_shows_its_stored_knobs_and_times_without_them() {
        let knobs = EnvKnobs {
            attack: 3,
            decay: 127,
            release: 40,
        };
        let mut l = SynthLayerDecoded {
            filter_env_amount: 0.7,
            filter_velocity: true,
            kb_track: 2,
            knobs: Some(StripKnobs {
                amp: EnvKnobs::default(),
                filter: knobs,
            }),
            ..Default::default()
        };
        let f = SynthFilter::from_decoded(&l);
        assert_eq!(f.env_knobs, [3, 127, 40]);
        assert_eq!((f.env_amt, f.velocity, f.kb_track), (0.7, true, 2));
        l.knobs = None;
        l.filter_env_attack_ms = ENV_ATTACK_MS_TABLE[60];
        assert_eq!(SynthFilter::from_decoded(&l).env_knobs[0], 60);
    }

    #[test]
    fn a_followed_time_keeps_a_knob_that_already_shows_it() {
        // attack steps 101 and 102 show the same time
        assert_eq!(ENV_ATTACK_MS_TABLE[101], ENV_ATTACK_MS_TABLE[102]);
        let secs = ENV_ATTACK_MS_TABLE[102] / 1000.0;
        let mut f = SynthFilter::default();
        f.follow_secs(0, secs);
        assert_eq!(f.env_knobs[0], 101);
        f.env_knobs[0] = 102;
        f.follow_secs(0, secs);
        assert_eq!(f.env_knobs[0], 102);
    }

    #[test]
    fn a_program_shows_the_filter_switch_and_lp_hp() {
        let l = SynthLayerDecoded {
            filter_on: false,
            raw: Some(nord_core::cbin::synth_raw::SynthLayerRaw {
                filter_type: 3,
                ..Default::default()
            }),
            ..Default::default()
        };
        let f = SynthFilter::from_decoded(&l);
        assert!(!f.on && f.lp_hp);
    }

    #[test]
    fn the_readout_is_the_instrument_time() {
        assert_eq!(knob_label(0, 0), "0.5 ms");
        assert_eq!(knob_label(1, 127), "Hold");
        assert_eq!(knob_label(2, 127), "45.0 s");
    }
}
