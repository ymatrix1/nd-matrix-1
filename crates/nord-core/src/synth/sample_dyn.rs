//! SAMPLES option `Natural / No Dyn / Fast Atk` (manual p.29, PITCH/SMP right dial; audit gap G25,
//! `kSmpDynamic`).
//!
//! | Option | Default | With `sample_pitch_fw` |
//! |---|---|---|
//! | Natural | the key picks the zone and the velocity of the level | the same |
//! | No Dyn | every note plays like [`NO_DYN_VELOCITY`] | only the zone does; amp and filter velocity follow the key |
//! | Fast Atk | starts [`FAST_ATK_SKIP_SEC`] into the zone | starts at the stroke's own position |
//! | stored 3 | as No Dyn and Fast Atk | as Fast Atk (the key picks the zone too) |
//!
//! VERIFIED (run, `tools/sample_dyn_check.py`): the stored `kSmpDynamic` words 1 and 2 set the DSP's
//! No Dyn word, 0 and 3 clear it, and it forces the velocity weight of the sample's own `\0sty`
//! fields to full; the program's amp and filter velocity do not change
//! ([sample-style-chunk](../../../../docs/research/sample-style-chunk.md)). The engine has no model
//! of those sample fields. No velocity reaches the zone choice by default (D1706a); the No Dyn
//! zone velocity below acts only under `--legacy-sample-zone-select`. ASSUMED: which panel label
//! each stored word has (OQ78).

use super::{LoadedSynthSample, SynthLayer};

/// SAMPLES dynamics option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SampleDynamics {
    /// Recorded dynamics (default).
    #[default]
    Natural,
    /// No velocity-controlled dynamics.
    NoDyn,
    /// Skip the natural attack of the recording.
    FastAtk,
    /// Stored value 3 (`kSmpDynamic` is a 2 bit field, `arm-edit-params.csv` row 361, range
    /// `0..=3`). The default engine plays it as both options (ASSUMED). The DSP does not: 3 starts
    /// like Fast Atk and leaves the No Dyn word clear (VERIFIED, run, `tools/sample_dyn_check.py`),
    /// which `sample_pitch_fw` follows.
    NoDynFastAtk,
}

impl SampleDynamics {
    /// Panel index `0..=3` (Natural, No Dyn, Fast Atk, [`Self::NoDynFastAtk`]: the stored word);
    /// anything above is Natural.
    pub fn from_index(i: u8) -> Self {
        if i <= 3 {
            Self::from_stored(i)
        } else {
            Self::Natural
        }
    }

    /// The stored `kSmpDynamic` word `0..=3` of a program. The names are the engine's: in the DSP
    /// words 2 and 3 start at Fast Atk's frame and words 1 and 2 (not 3) set the No Dyn word.
    pub fn from_stored(v: u8) -> Self {
        match v & 3 {
            1 => Self::NoDyn,
            2 => Self::FastAtk,
            3 => Self::NoDynFastAtk,
            _ => Self::Natural,
        }
    }

    /// No velocity-controlled dynamics.
    pub fn no_dyn(self) -> bool {
        matches!(self, Self::NoDyn | Self::NoDynFastAtk)
    }

    /// The DSP's No Dyn word is set, which forces the velocity weight of the sample's own `\0sty`
    /// fields to full. VERIFIED (run, `tools/sample_dyn_check.py`): stored words 1 and 2 only.
    pub fn no_dyn_word(self) -> bool {
        matches!(self, Self::NoDyn | Self::FastAtk)
    }

    /// The recorded attack is skipped.
    pub fn fast_atk(self) -> bool {
        matches!(self, Self::FastAtk | Self::NoDynFastAtk)
    }
}

/// ASSUMED: No Dyn plays every note as velocity 100 (a firm, not maximal, stroke): the zone choice,
/// and without `sample_pitch_fw` also the amp velocity gain and the filter velocity.
pub const NO_DYN_VELOCITY: u8 = 100;
/// ASSUMED: Fast Atk starts 40 ms into the recording, past the hammer / bow noise of a typical
/// multisample attack and short enough to keep the body of the note.
pub const FAST_ATK_SKIP_SEC: f64 = 0.040;

impl SynthLayer {
    /// Velocity the amp and filter velocity of a sample note see after the dynamics option.
    pub(super) fn sample_dyn_velocity(&self, velocity: u8) -> u8 {
        if self.sample_dynamics.no_dyn() && !self.sample_pitch_fw {
            NO_DYN_VELOCITY
        } else {
            velocity
        }
    }

    /// Velocity a sample note picks its zone by after the dynamics option; `None` under
    /// `sample_zone_fw`, where no velocity reaches the choice (`SynthSampleSound::zone_for`).
    pub(super) fn sample_zone_velocity(&self, velocity: u8) -> Option<u8> {
        if self.sample_zone_fw {
            return None;
        }
        // The stored word 3 leaves the No Dyn word clear (VERIFIED, run), so with the firmware's
        // rule it picks like Natural (ASSUMED: no zone choice was measured).
        // Check: `with_the_firmware_pitch_no_dyn_keeps_the_program_velocity`.
        let fixed = match self.sample_dynamics {
            SampleDynamics::NoDyn => true,
            SampleDynamics::NoDynFastAtk => !self.sample_pitch_fw,
            _ => false,
        };
        Some(if fixed { NO_DYN_VELOCITY } else { velocity })
    }

    /// Start position (zone samples) of a new sample voice after the dynamics option.
    pub(super) fn sample_dyn_start(&self, zone: &LoadedSynthSample) -> f64 {
        start_in(zone, self.sample_dynamics.fast_atk(), self.sample_pitch_fw)
    }
}

/// Where a voice starts reading `zone`: `fast_atk` as the note has it, `fw` for the firmware's
/// pitch (`sample_pitch_fw`).
pub(super) fn start_in(zone: &LoadedSynthSample, fast_atk: bool, fw: bool) -> f64 {
    if !fast_atk {
        return 0.0;
    }
    // The firmware's start is the stroke's own (VERIFIED, `synth-sample-loop-words.md`).
    // Check: `with_the_firmware_pitch_fast_attack_starts_where_the_stroke_says`.
    if let Some(frame) = zone.fast_start.filter(|_| fw) {
        return frame as f64;
    }
    let skip = (FAST_ATK_SKIP_SEC * f64::from(zone.sample_rate)).floor();
    // Keep half of a short recording and never start past the loop end.
    let limit = zone.loop_end.unwrap_or(zone.pcm.len()).min(zone.pcm.len());
    skip.min(limit as f64 * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{SynthOscMode, SynthSampleSound};
    use std::sync::Arc;

    fn zone(amplitude: f32, vel_low: u8, vel_high: u8) -> LoadedSynthSample {
        let pcm: Vec<f32> = (0..48_000)
            .map(|i| amplitude * (i as f32 * 0.05).sin())
            .collect();
        LoadedSynthSample {
            root_key: 60,
            key_low: 0,
            key_high: 127,
            vel_low,
            vel_high,
            sample_rate: 48_000.0,
            pcm: pcm.into(),
            pcm_right: None,
            loop_start: None,
            loop_end: None,
            loop_crossfade: 0,
            deemphasis: None,
            decay_loop: None,
            fast_start: None,
            stroke_gain: 1.0,
        }
    }

    #[test]
    fn the_no_dyn_word_is_set_by_stored_words_1_and_2() {
        let set: Vec<bool> = (0..4)
            .map(|v| SampleDynamics::from_stored(v).no_dyn_word())
            .collect();
        assert_eq!(set, [false, true, true, false]);
    }

    fn layer(dynamics: SampleDynamics) -> SynthLayer {
        let sound = SynthSampleSound::from_zones("L", vec![zone(0.1, 1, 64), zone(0.4, 65, 127)]);
        let mut s = SynthLayer::new(48_000.0);
        s.osc_mode = SynthOscMode::Sample;
        s.load_sample(Some(Arc::new(sound)));
        s.sample_dynamics = dynamics;
        // the velocity layers these tests tell the options apart by, under the legacy pitch
        s.sample_zone_fw = false;
        s.sample_pitch_fw = false;
        s
    }

    #[test]
    fn index_maps_the_three_panel_options() {
        assert_eq!(SampleDynamics::from_index(0), SampleDynamics::Natural);
        assert_eq!(SampleDynamics::from_index(1), SampleDynamics::NoDyn);
        assert_eq!(SampleDynamics::from_index(2), SampleDynamics::FastAtk);
        assert_eq!(SampleDynamics::from_index(3), SampleDynamics::NoDynFastAtk);
        assert_eq!(SampleDynamics::from_index(9), SampleDynamics::Natural);
    }

    #[test]
    fn the_stored_two_bit_word_maps_to_the_four_options() {
        let all: Vec<_> = (0..=3).map(SampleDynamics::from_stored).collect();
        assert_eq!(
            all,
            vec![
                SampleDynamics::Natural,
                SampleDynamics::NoDyn,
                SampleDynamics::FastAtk,
                SampleDynamics::NoDynFastAtk
            ]
        );
        assert_eq!(SampleDynamics::from_stored(4), SampleDynamics::Natural);
        assert!(all[3].no_dyn() && all[3].fast_atk());
        assert!(all[1].no_dyn() && !all[1].fast_atk());
    }

    #[test]
    fn both_options_together_ignore_velocity_and_skip_the_attack() {
        let mut s = layer(SampleDynamics::NoDynFastAtk);
        s.note_on(60, 20);
        assert_eq!(s.voices[0].sample_zone_idx, Some(1), "velocity 100 layer");
        assert_eq!(s.voices[0].sample_pos, 1920.0);
    }

    #[test]
    fn natural_keeps_velocity_layers_and_no_dyn_ignores_velocity() {
        let mut soft = layer(SampleDynamics::Natural);
        soft.note_on(60, 20);
        assert_eq!(soft.voices[0].sample_zone_idx, Some(0));
        let (mut a, mut b) = (layer(SampleDynamics::NoDyn), layer(SampleDynamics::NoDyn));
        a.note_on(60, 20);
        b.note_on(60, 127);
        assert_eq!(a.voices[0].sample_zone_idx, b.voices[0].sample_zone_idx);
        assert_eq!(a.voices[0].sample_zone_idx, Some(1));
        assert_eq!(a.voices[0].velocity, b.voices[0].velocity);
    }

    #[test]
    fn with_the_firmware_pitch_no_dyn_keeps_the_program_velocity() {
        let play = |dynamics, velocity| {
            let mut s = layer(dynamics);
            s.sample_pitch_fw = true;
            s.note_on(60, velocity);
            (s.voices[0].velocity, s.voices[0].sample_zone_idx)
        };
        let key = |velocity: u8| f32::from(velocity) / 127.0;
        for dynamics in [SampleDynamics::NoDyn, SampleDynamics::NoDynFastAtk] {
            assert_eq!(play(dynamics, 20).0, key(20));
            assert_eq!(play(dynamics, 127).0, key(127));
        }
        // Stored 1 keeps one zone; stored 3 has the No Dyn word clear, so the key picks the zone.
        assert_eq!(play(SampleDynamics::NoDyn, 20).1, Some(1));
        assert_eq!(play(SampleDynamics::NoDynFastAtk, 20).1, Some(0));
        assert_eq!(play(SampleDynamics::NoDynFastAtk, 127).1, Some(1));
    }

    #[test]
    fn fast_attack_starts_inside_the_recording_only_for_fast_atk() {
        let mut nat = layer(SampleDynamics::Natural);
        nat.note_on(60, 100);
        assert_eq!(nat.voices[0].sample_pos, 0.0);
        let mut fast = layer(SampleDynamics::FastAtk);
        fast.note_on(60, 100);
        assert_eq!(fast.voices[0].sample_pos, 1920.0, "40 ms at 48 kHz");
    }

    #[test]
    fn with_the_firmware_pitch_fast_attack_starts_where_the_stroke_says() {
        let mut z = zone(0.1, 1, 127);
        z.fast_start = Some(30_000);
        let mut s = SynthLayer::new(48_000.0);
        s.sample_dynamics = SampleDynamics::FastAtk;
        s.sample_pitch_fw = false;
        assert_eq!(
            s.sample_dyn_start(&z),
            1920.0,
            "the legacy law keeps its skip"
        );
        s.sample_pitch_fw = true;
        assert_eq!(s.sample_dyn_start(&z), 30_000.0);
        s.sample_dynamics = SampleDynamics::Natural;
        assert_eq!(s.sample_dyn_start(&z), 0.0);
    }

    #[test]
    fn fast_attack_never_starts_past_the_middle_of_a_short_zone() {
        let mut z = zone(0.1, 1, 127);
        z.pcm = vec![0.1f32; 1000].into();
        z.loop_end = Some(600);
        let mut s = SynthLayer::new(48_000.0);
        s.sample_dynamics = SampleDynamics::FastAtk;
        assert_eq!(s.sample_dyn_start(&z), 300.0);
    }
}
