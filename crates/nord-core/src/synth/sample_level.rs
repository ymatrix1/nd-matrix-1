//! The level of a sample note: the two Q20 gains of the `.nsmp4` map, not the stroke's dB word
//! (`docs/research/sample-map-gain.md`).
//!
//! ASSUMED: this port applies the law measured on the firmware; its unit tests check it only
//! against that design. The firmware finding (`docs/research/sample-map-gain.md`,
//! `tools/sample_map_gain_check.py`, LLE) is that lowering the header gain or the gain of the
//! sounding key by 12 dB lowers the output by 12 dB, and changing the stroke gain
//! (`\0stk +0x39`) does not. The tool does not run this code. The absolute level is not matched.

use super::{LoadedSynthSample, SynthSampleSound, SynthVoice};
use crate::cbin::SampleMapGains;
use std::sync::Arc;

/// Linear level per sounding key: header gain times key gain.
///
/// ASSUMED: the product, from the firmware finding that each gain moves the LLE level dB for dB
/// ([sample-map-gain](../../../../docs/research/sample-map-gain.md)); unit tested, not run
/// against the LLE. ASSUMED: a negative key value plays silent.
pub fn key_levels(gains: &SampleMapGains) -> Arc<[f32; 128]> {
    const UNITY: f64 = (1u32 << 20) as f64;
    let header = f64::from(gains.header_q20) / UNITY;
    Arc::new(std::array::from_fn(|k| {
        (header * f64::from(gains.key_gains_q20[k].max(0)) / UNITY) as f32
    }))
}

impl SynthSampleSound {
    /// The map level of `key`, `None` for a sample without map gains (synthetic, or a `\0map`
    /// version other than 21, which keeps the stroke gain: ASSUMED).
    pub(crate) fn map_level(&self, key: i32) -> Option<f32> {
        let levels = self.key_levels.as_ref()?;
        Some(levels[key.clamp(0, 127) as usize])
    }
}

/// What the zone read of `zone` is multiplied by: under the map law the stroke gain that the PCM
/// was decoded with is taken out again.
pub(super) fn zone_gain(zone: &LoadedSynthSample, map_law: bool) -> f32 {
    if map_law {
        zone.stroke_gain.recip()
    } else {
        1.0
    }
}

impl SynthVoice {
    /// Latches the level of a new sample note. `key` is the sounding key (layer octave included).
    /// ASSUMED: the sounding key, as the firmware reads record 72 for a struck 60 one octave up
    /// ([sample-map-gain](../../../../docs/research/sample-map-gain.md)); the port is not run
    /// against the LLE. ASSUMED: the level stays that of note-on when a Legato / Mono retarget or
    /// an octave slot change moves the sounding key; the firmware was not measured there.
    pub(super) fn latch_sample_level(
        &mut self,
        sound: Option<&SynthSampleSound>,
        key: i32,
        enabled: bool,
    ) {
        let level = sound.filter(|_| enabled).and_then(|s| s.map_level(key));
        self.sample_map_law = level.is_some();
        self.sample_level = level.unwrap_or(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SynthLayer;

    fn gains(header_db: f64, key: usize, key_db: f64) -> SampleMapGains {
        let q20 = |db: f64| (10f64.powf(db / 20.0) * f64::from(1u32 << 20)).round();
        let mut payload = vec![0u8; 0x524];
        payload[..3].copy_from_slice(&(q20(header_db) as u32).to_be_bytes()[1..]);
        for k in 0..128 {
            let v = q20(if k == key { key_db } else { 0.0 }) as u32;
            payload[6 + 10 * k..9 + 10 * k].copy_from_slice(&v.to_be_bytes()[1..]);
        }
        SampleMapGains::parse(&payload).expect("payload")
    }

    fn peak(enabled: bool, octave: i8, stroke_gain: f32) -> f32 {
        let pcm = [0.02f32; 4096];
        let mut sound =
            SynthSampleSound::new_synthetic("m", 60, &pcm, 48_000.0, Some((1, 4000)), 0);
        sound.key_levels = Some(key_levels(&gains(6.0, 72, -12.0)));
        sound.zones[0].stroke_gain = stroke_gain;
        let mut layer = SynthLayer::new(48_000.0);
        layer.osc_mode = crate::synth::SynthOscMode::Sample;
        layer.sample_map_gain = enabled;
        layer.load_sample(Some(Arc::new(sound)));
        layer.octave_offset = octave;
        layer.note_on(60, 100);
        (0..2_000).fold(0.0, |m, _| m.max(layer.render_frame()[0].abs()))
    }

    #[test]
    fn the_levels_are_header_times_key() {
        let l = key_levels(&gains(6.0, 72, -12.0));
        assert!((20.0 * l[60].log10() - 6.0).abs() < 0.01);
        assert!((20.0 * l[72].log10() + 6.0).abs() < 0.01);
    }

    #[test]
    fn the_sounding_key_picks_the_gain_and_the_stroke_gain_is_taken_out() {
        let db = |a: f32, b: f32| 20.0 * (a / b).log10();
        assert!((db(peak(true, 1, 1.0), peak(true, 0, 1.0)) + 12.0).abs() < 0.5);
        assert!((db(peak(true, 0, 2.0), peak(true, 0, 1.0)) + 6.02).abs() < 0.1);
        assert!((db(peak(false, 0, 2.0), peak(false, 0, 1.0))).abs() < 0.01);
        assert!((db(peak(true, 0, 1.0), peak(false, 0, 1.0)) - 6.0).abs() < 0.5);
    }

    /// Frames around a Legato change of octave slot, every zone carrying `stroke_gain`.
    fn across_a_slot_change(unison: u8, stroke_gain: f32) -> Vec<[f32; 2]> {
        let pcm: Vec<f32> = (0..100_000)
            .map(|i| 0.02 * (i as f32 / 32.0).sin())
            .collect();
        let mut sound = SynthSampleSound::new_synthetic("s", 48, &pcm, 48_000.0, None, 0);
        let first = sound.zones[0].clone();
        sound.zones = [48u8, 60, 72]
            .iter()
            .map(|&root| {
                let mut zone = first.clone();
                zone.root_key = root;
                zone.key_low = if root == 48 { 0 } else { root - 6 };
                zone.key_high = if root == 72 { 127 } else { root + 5 };
                zone.stroke_gain = stroke_gain;
                zone
            })
            .collect();
        sound.key_levels = Some(key_levels(&gains(0.0, 0, 0.0)));
        sound.unison = Some(crate::cbin::SampleUnison {
            keys: std::array::from_fn(|k| [k as u8; 4]),
            width: [70; 3],
            detune_raw: crate::cbin::sample_unison::DEFAULT_DETUNE_RAW,
            centre_q20: 0x0804DD,
        });
        let mut layer = SynthLayer::new(48_000.0);
        layer.osc_mode = crate::synth::SynthOscMode::Sample;
        layer.sample_map_gain = true;
        layer.sample_pitch_fw = true;
        layer.sample_slots_fw = true;
        layer.sample_unison_fw = true;
        layer.unison = unison;
        layer.mono = true;
        layer.legato = true;
        layer.filter_on = false;
        layer.load_sample(Some(Arc::new(sound)));
        layer.note_on(48, 100);
        let mut out: Vec<_> = (0..500).map(|_| layer.render_frame()).collect();
        layer.note_on(60, 100);
        out.extend((0..500).map(|_| layer.render_frame()));
        out
    }

    #[test]
    fn the_stroke_gain_is_taken_out_of_the_unison_and_slot_fade_reads() {
        for unison in [0, 3] {
            let one = across_a_slot_change(unison, 1.0);
            let two = across_a_slot_change(unison, 2.0);
            assert!(one[500..].iter().any(|f| f[0].abs() > 1e-4));
            for (i, (a, b)) in one.iter().zip(&two).enumerate() {
                for c in 0..2 {
                    assert!(
                        (a[c] - 2.0 * b[c]).abs() < 1e-6,
                        "unison {unison} frame {i}"
                    );
                }
            }
        }
    }
}
