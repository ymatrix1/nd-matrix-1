//! Pre-decoded multisample instruments for the Synth `SAMPLES` oscillator.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Timbre brightness damping curve for `SAMPLES` oscillator playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SampleTimbre {
    #[default]
    Off,
    Soft,
    Bright,
}

/// Pre-loaded single-zone multisample waveform ready for lock-free real-time synthesis.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedSynthSample {
    pub root_key: u8,
    pub key_low: u8,
    pub key_high: u8,
    /// Lowest key velocity (`1..=127`) that selects this zone (the `.nsmp4` map record velocity
    /// minimum; `1` for a zone that covers every velocity).
    pub vel_low: u8,
    /// Highest key velocity (`1..=127`) that selects this zone (the map record velocity maximum).
    pub vel_high: u8,
    pub sample_rate: f32,
    pub pcm: Arc<[f32]>,
    pub pcm_right: Option<Arc<[f32]>>,
    pub loop_start: Option<usize>,
    pub loop_end: Option<usize>,
    pub loop_crossfade: usize,
    /// Loop of a stroke that fades as it loops, `(start frame, decay field)`; only played with
    /// `SynthLayer::sample_loop_fw`.
    pub decay_loop: Option<(usize, u16)>,
    /// `(left, right)` PCM after the stroke's tail filter ([`crate::cbin::sample_tail`]), for the
    /// opt-in `--sample-deemphasis`; `None` when the stroke's selector passes through.
    pub deemphasis: Option<DeemphasizedPcm>,
    /// Frame the firmware starts at under Fast Atk (`0`: the sample keeps its start), `None` for a
    /// zone without the field. Played with `sample_pitch_fw` (`synth/sample_dyn.rs`).
    pub fast_start: Option<usize>,
    /// The stroke gain `pcm` was scaled by at decode, taken out again where the map gains rule
    /// (`synth/sample_level.rs`); 1.0 for synthetic zones.
    pub stroke_gain: f32,
}

/// Left and optional right PCM of a zone after the SY tail filter.
pub type DeemphasizedPcm = (Arc<[f32]>, Option<Arc<[f32]>>);

/// Pre-decoded playable multisample instrument for `SynthOscMode::Sample`.
#[derive(Debug, Clone, PartialEq)]
pub struct SynthSampleSound {
    pub name: String,
    pub zones: Vec<LoadedSynthSample>,
    /// Per-sample preset of the `.nsmp4` `\0sty` chunk (`None`: synthetic or chunk missing, the
    /// layer then uses the `ASSUMED` constants of `synth::sample_preset`).
    pub style: Option<crate::cbin::SampleStyle>,
    /// Unison neighbours and width of the sample (`None`: not from an `.nsmp4`); read with
    /// `sample_pitch_fw` (`synth/sample_unison.rs`).
    pub unison: Option<crate::cbin::SampleUnison>,
    /// Fine tune of the sample in 1/3072 octave ([`crate::cbin::Nsmp4Instrument::fine_tune`]);
    /// read with `sample_pitch_fw`.
    pub fine_tune: i32,
    /// Level per sounding key from the map gains (`synth/sample_level.rs`), `None` without them.
    pub key_levels: Option<Arc<[f32; 128]>>,
}

impl SynthSampleSound {
    /// Creates a synthetic single-zone multisample fixture for deterministic rendering/tests.
    pub fn new_synthetic(
        name: &str,
        root_key: u8,
        pcm: &[f32],
        sample_rate: f32,
        loop_range: Option<(usize, usize)>,
        loop_crossfade: usize,
    ) -> Self {
        let (loop_start, loop_end) = match loop_range {
            Some((s, e)) if e > s && e <= pcm.len() => (Some(s), Some(e)),
            _ => (None, None),
        };
        Self {
            name: name.to_string(),
            zones: vec![LoadedSynthSample {
                root_key,
                key_low: 0,
                key_high: 127,
                vel_low: 1,
                vel_high: 127,
                sample_rate: sample_rate.max(8000.0),
                pcm: pcm.to_vec().into(),
                pcm_right: None,
                loop_start,
                loop_end,
                loop_crossfade,
                deemphasis: None,
                decay_loop: None,
                fast_start: None,
                stroke_gain: 1.0,
            }],
            style: None,
            unison: None,
            fine_tune: 0,
            key_levels: None,
        }
    }

    /// Creates a multi-zone sample sound from pre-decoded key/velocity zones.
    pub fn from_zones(name: &str, zones: Vec<LoadedSynthSample>) -> Self {
        Self {
            name: name.to_string(),
            zones,
            style: None,
            unison: None,
            fine_tune: 0,
            key_levels: None,
        }
    }

    /// The rate the firmware pitches `zone` by: its stroke rate moved by the sample's fine tune.
    /// The ARM adds the fine tune to the zone tune it derives from that rate
    /// (`sinc::pitch_law::zone_tune_q8`), so this is the rate to give `step_join::output_step`.
    #[must_use]
    pub fn tuned_rate(&self, zone: &LoadedSynthSample) -> f64 {
        f64::from(zone.sample_rate) * (f64::from(self.fine_tune) / 3072.0).exp2()
    }

    /// Parses and decodes a clean-room `.nsmp4` byte slice into a playable `SynthSampleSound`.
    pub fn from_nsmp4_bytes(bytes: &[u8]) -> Result<Self, crate::cbin::CbinError> {
        struct DecodedStrokeCache<'a> {
            id: u32,
            left: Arc<[f32]>,
            right: Option<Arc<[f32]>>,
            deemphasis: Option<DeemphasizedPcm>,
            meta: &'a crate::cbin::Nsmp4DecodedStroke,
        }

        let inst = crate::cbin::Nsmp4Instrument::parse(bytes)?;
        let keeps_start = inst.fast_atk_keeps_start;
        let fast_start = |frame: Option<usize>| if keeps_start { Some(0) } else { frame };
        let decoded = inst.decode_strokes(bytes)?;
        let mut by_id = Vec::with_capacity(decoded.len());
        for stroke in &decoded {
            let g = stroke.gain_linear();
            let left: Vec<f32> = stroke.left.iter().map(|&s| s * g).collect();
            let right: Option<Arc<[f32]>> = stroke
                .right
                .as_ref()
                .map(|r| r.iter().map(|&s| s * g).collect::<Vec<f32>>().into());
            let deemphasis = crate::cbin::tail_coefficients(stroke.tail_mode).map(|k| {
                let tail = |x: &[f32]| Arc::<[f32]>::from(crate::cbin::apply_tail(x, k));
                (tail(&left), right.as_deref().map(tail))
            });
            by_id.push(DecodedStrokeCache {
                deemphasis,
                id: stroke.stroke_id,
                left: left.into(),
                right,
                meta: stroke,
            });
        }

        let mut zones = Vec::with_capacity(inst.zones.len());
        for z in &inst.zones {
            if let Some(entry) = by_id.iter().find(|e| e.id == z.stroke_id) {
                let root_key = if z.root_key > 0 {
                    z.root_key
                } else {
                    entry.meta.root_key
                };
                zones.push(LoadedSynthSample {
                    root_key,
                    key_low: z.key_low,
                    key_high: z.key_high,
                    vel_low: z.vel_low.max(1),
                    vel_high: z.vel_high.clamp(1, 127),
                    sample_rate: f32::from(entry.meta.sample_rate.max(8000)),
                    pcm: Arc::clone(&entry.left),
                    pcm_right: entry.right.clone(),
                    loop_start: entry.meta.loop_start,
                    loop_end: entry.meta.loop_end,
                    loop_crossfade: 0,
                    deemphasis: entry.deemphasis.clone(),
                    decay_loop: entry.meta.decay_loop,
                    fast_start: fast_start(entry.meta.fast_start),
                    stroke_gain: entry.meta.gain_linear(),
                });
            }
        }

        if zones.is_empty() {
            for entry in &by_id {
                zones.push(LoadedSynthSample {
                    root_key: entry.meta.root_key,
                    key_low: 0,
                    key_high: 127,
                    vel_low: 1,
                    vel_high: 127,
                    sample_rate: f32::from(entry.meta.sample_rate.max(8000)),
                    pcm: Arc::clone(&entry.left),
                    pcm_right: entry.right.clone(),
                    loop_start: entry.meta.loop_start,
                    loop_end: entry.meta.loop_end,
                    loop_crossfade: 0,
                    deemphasis: entry.deemphasis.clone(),
                    decay_loop: entry.meta.decay_loop,
                    fast_start: fast_start(entry.meta.fast_start),
                    stroke_gain: entry.meta.gain_linear(),
                });
            }
        }

        Ok(Self {
            name: inst.name,
            zones,
            style: inst.style,
            unison: inst.unison,
            fine_tune: inst.fine_tune,
            key_levels: inst.map_gains.as_ref().map(crate::synth::sample_key_levels),
        })
    }

    /// Resolves the zone index for a MIDI note.
    ///
    /// `velocity` `None` is the firmware's rule (default since D1706a): the last zone in map order
    /// covering the key, whatever its velocity range. VERIFIED (LLE, three factory samples with
    /// patched map records, `tools/sample_zone_velocity_check.py`,
    /// [sample-zone-selection](../../docs/research/sample-zone-selection.md)): velocity 20 and 110
    /// pick the same zone under overlapping, split and gapped ranges, and of two overlapping
    /// records the later one wins. ASSUMED: a key no zone covers takes the nearest root (not run).
    ///
    /// `Some(velocity)` is `--legacy-sample-zone-select`. Order: the first zone whose key range and velocity range both match; else the first zone
    /// covering the key whatever the velocity (a velocity gap in the map); else the nearest root,
    /// preferring zones whose velocity range matches.
    ///
    /// VERIFIED (data): no factory sample has velocity layers. In all 195 `.nsmp4` of the factory
    /// bank every map record reaches velocity 127 from 0 or 1 and no two records share a key
    /// (`cbin/sample.rs`, [sample-pitch-census](../../docs/research/sample-pitch-census.md); checked by
    /// `tests/real_bank_sample_layers.rs::no_factory_sample_has_velocity_layers` when the bank is
    /// present), so
    /// the velocity test never chooses between factory zones; it acts on other samples. An
    /// earlier reading of "2 or more ranges" per sample came from records read two bytes early.
    /// The stored `SmpDynamic` word reaches the layer on a program load (`synth/sample_dyn.rs`);
    /// the zone choice here does not depend on it.
    pub(crate) fn zone_for(&self, note: u8, velocity: Option<u8>) -> Option<usize> {
        let playable = |z: &LoadedSynthSample| !z.pcm.is_empty();
        let in_key = |z: &LoadedSynthSample| note >= z.key_low && note <= z.key_high;
        if velocity.is_none() {
            if let Some(pos) = self.zones.iter().rposition(|z| playable(z) && in_key(z)) {
                return Some(pos);
            }
        }
        let in_vel =
            |z: &LoadedSynthSample| velocity.is_none_or(|v| v >= z.vel_low && v <= z.vel_high);
        let find = |want: &dyn Fn(&LoadedSynthSample) -> bool| {
            self.zones.iter().position(|z| playable(z) && want(z))
        };
        if let Some(pos) = find(&|z| in_key(z) && in_vel(z)).or_else(|| find(&|z| in_key(z))) {
            return Some(pos);
        }
        let nearest = |vel_matters: bool| {
            self.zones
                .iter()
                .enumerate()
                .filter(|(_, z)| playable(z) && (!vel_matters || in_vel(z)))
                .min_by_key(|(_, z)| (i16::from(z.root_key) - i16::from(note)).unsigned_abs())
                .map(|(i, _)| i)
        };
        nearest(true).or_else(|| nearest(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fine_tune_moves_the_rate_the_firmware_pitches_by() {
        let mut s = SynthSampleSound::new_synthetic("t", 60, &[0.0; 4], 35_002.0, None, 0);
        assert_eq!(s.tuned_rate(&s.zones[0]), 35_002.0);
        s.fine_tune = 40;
        let cents = 1200.0 * (s.tuned_rate(&s.zones[0]) / 35_002.0).log2();
        assert!((cents - 15.625).abs() < 1e-9, "{cents}");
    }

    #[test]
    fn synthetic_sound_clamps_rate_and_validates_loop() {
        let pcm = [0.0, 0.5, -0.5, 0.25];
        let looped = SynthSampleSound::new_synthetic("loop", 60, &pcm, 100.0, Some((1, 3)), 0);
        assert_eq!(looped.zones[0].sample_rate, 8000.0);
        assert_eq!(looped.zones[0].loop_start, Some(1));
        assert_eq!(looped.zones[0].loop_end, Some(3));
        let bad = SynthSampleSound::new_synthetic("bad", 60, &pcm, 44_100.0, Some((3, 9)), 0);
        assert_eq!(bad.zones[0].loop_start, None);
        assert_eq!(bad.name, "bad");
    }

    #[test]
    fn zone_for_note_picks_the_zone_covering_or_nearest_to_the_note() {
        let zone = |root, lo, hi| LoadedSynthSample {
            root_key: root,
            key_low: lo,
            key_high: hi,
            vel_low: 1,
            vel_high: 127,
            sample_rate: 48_000.0,
            pcm: vec![0.0f32; 4].into(),
            pcm_right: None,
            loop_start: None,
            loop_end: None,
            loop_crossfade: 0,
            deemphasis: None,
            decay_loop: None,
            fast_start: None,
            stroke_gain: 1.0,
        };
        let sound = SynthSampleSound::from_zones("two", vec![zone(48, 0, 59), zone(72, 60, 127)]);
        assert_eq!(sound.zone_for(40, Some(100)), Some(0));
        assert_eq!(sound.zone_for(90, Some(100)), Some(1));
        assert_eq!(
            SynthSampleSound::from_zones("none", vec![]).zone_for(60, Some(100)),
            None
        );
    }

    fn layered_zone(root: u8, lo: u8, hi: u8, vel_low: u8, vel_high: u8) -> LoadedSynthSample {
        LoadedSynthSample {
            root_key: root,
            key_low: lo,
            key_high: hi,
            vel_low,
            vel_high,
            sample_rate: 48_000.0,
            pcm: vec![0.0f32; 4].into(),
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
    fn zone_for_picks_the_velocity_layer_that_covers_the_key_velocity() {
        // two layers on the same keys: soft 1..=64, loud 65..=127 (the factory multisample shape)
        let sound = SynthSampleSound::from_zones(
            "layered",
            vec![
                layered_zone(60, 0, 127, 1, 64),
                layered_zone(60, 0, 127, 65, 127),
            ],
        );
        assert_eq!(sound.zone_for(60, Some(1)), Some(0));
        assert_eq!(sound.zone_for(60, Some(64)), Some(0));
        assert_eq!(sound.zone_for(60, Some(65)), Some(1));
        assert_eq!(sound.zone_for(60, Some(127)), Some(1));
    }

    #[test]
    fn zone_for_falls_back_to_the_key_when_the_velocity_ranges_leave_a_gap() {
        let sound = SynthSampleSound::from_zones(
            "gap",
            vec![
                layered_zone(60, 0, 127, 1, 40),
                layered_zone(60, 0, 127, 80, 127),
            ],
        );
        assert_eq!(
            sound.zone_for(60, Some(60)),
            Some(0),
            "gap keeps the first key zone"
        );
    }

    #[test]
    fn zone_for_prefers_a_velocity_match_among_the_nearest_roots() {
        // no zone covers key 100: the nearest roots are 84 (soft only) and 72 (loud only)
        let sound = SynthSampleSound::from_zones(
            "far",
            vec![
                layered_zone(84, 60, 90, 1, 64),
                layered_zone(72, 40, 90, 65, 127),
            ],
        );
        assert_eq!(
            sound.zone_for(100, Some(100)),
            Some(1),
            "loud layer despite the farther root"
        );
        assert_eq!(sound.zone_for(100, Some(10)), Some(0));
    }

    #[test]
    fn sample_timbre_defaults_off() {
        assert_eq!(SampleTimbre::default(), SampleTimbre::Off);
    }

    #[test]
    fn the_firmware_rule_takes_the_last_covering_zone_and_ignores_velocity() {
        let zone = |lo, hi, vel_low, vel_high| LoadedSynthSample {
            key_low: lo,
            key_high: hi,
            vel_low,
            vel_high,
            ..SynthSampleSound::new_synthetic("z", 60, &[0.1; 4], 48_000.0, None, 0).zones[0]
                .clone()
        };
        let sound = SynthSampleSound::from_zones(
            "Overlap",
            vec![zone(60, 60, 64, 127), zone(58, 62, 1, 63)],
        );
        assert_eq!(sound.zone_for(60, None), Some(1));
        assert_eq!(sound.zone_for(60, Some(100)), Some(0));
        let gap = SynthSampleSound::from_zones("Gap", vec![zone(0, 127, 100, 127)]);
        assert_eq!(gap.zone_for(60, None), Some(0));
    }
}
