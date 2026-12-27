//! Unison on a `SAMPLES` layer as the firmware plays it, with `sample_pitch_fw`: not copies of
//! one recording but voices on the neighbouring zones, spread by the sample's own width.
//!
//! VERIFIED (LLE, `tools/sample_unison_check.py`,
//! [synth-sample-unison](../../../../docs/research/synth-sample-unison.md)) on the samples named
//! there; a re-run with a width 0 sample found other zones under held Legato (not traced). A sample without the
//! fields (not from an `.nsmp4`) keeps the copies of `render.rs`.

use super::sample_loop::{HeadAt, LoopHead};
use super::voice::SynthVoice;
use super::{LoadedSynthSample, SynthLayer, SynthSampleSound};
use crate::sinc::step_join::output_step;
use crate::sinc::SincKernelSet;

/// Detune of the two voices at setting 2 and of the two side voices at setting 3, cents, the
/// left-heavy voice up. VERIFIED (LLE zone words): `0.571..0.575` and `1.522..1.529`.
/// Check: `settings_two_and_three_detune_and_a_sample_of_width_zero_does_not`.
const DETUNE_2_CENTS: f64 = 0.573;
const DETUNE_3_CENTS: f64 = 1.525;

/// One voice of a sample Unison note.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct UnisonVoice {
    pub zone: usize,
    /// Its step over the note's own step.
    pub ratio: f64,
    /// Gains of the left and right channel. ASSUMED: the first word of the SY pair is the left.
    pub left: f32,
    pub right: f32,
}

/// The voices of a note, for the setting it started with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct UnisonPlan {
    pub level: u8,
    count: u8,
    voices: [UnisonVoice; 3],
}

impl UnisonPlan {
    pub fn voices(&self) -> &[UnisonVoice] {
        &self.voices[..usize::from(self.count)]
    }

    /// Whether both plans play the same zones in the same order.
    pub fn same_zones(&self, other: &Self) -> bool {
        let (a, b) = (self.voices().iter(), other.voices().iter());
        a.map(|v| v.zone).eq(b.map(|v| v.zone))
    }
}

/// The note a plan is made for.
#[derive(Debug, Clone, Copy)]
pub(super) struct UnisonNote {
    /// Key the zones are looked up with (layer octave included, coarse tune not).
    pub key: u8,
    /// Key the pitch counts from (coarse tune included).
    pub pitch_key: i32,
    pub velocity: Option<u8>,
    /// Unison setting, 1 to 3.
    pub level: u8,
    pub rate: f32,
}

/// The voices of `note`, `None` when the sample has no Unison fields or no zone for the key.
pub(super) fn plan(sound: &SynthSampleSound, note: UnisonNote) -> Option<UnisonPlan> {
    let data = sound.unison.as_ref()?;
    let level = note.level.min(3);
    if level == 0 {
        return None;
    }
    let zone_of = |key: u8| sound.zone_for(key, note.velocity);
    let own = zone_of(note.key)?;
    let [a, b, c, d] = *data.keys.get(usize::from(note.key))?;
    // The first of a pair that is not the zone already playing.
    let other = |first: u8, second: u8, taken: usize| {
        zone_of(first)
            .filter(|&z| z != taken)
            .or_else(|| zone_of(second))
            .unwrap_or(own)
    };
    let first = other(c, d, own);
    let second = other(a, b, first);

    let width = data.width[usize::from(level) - 1];
    let w = f32::from(width) / 100.0;
    let (strong, weak) = (((1.0 + w) / 2.0).sqrt(), ((1.0 - w) / 2.0).sqrt());
    // VERIFIED (LLE, one sample): the factory sample of width 0 is not detuned either.
    // Check: `settings_two_and_three_detune_and_a_sample_of_width_zero_does_not`.
    let cents = match (width, level) {
        (0, _) | (_, 1) => 0.0,
        (_, 2) => DETUNE_2_CENTS,
        _ => DETUNE_3_CENTS,
    };
    let step = |zone: &LoadedSynthSample| {
        output_step(
            note.pitch_key,
            i32::from(zone.root_key),
            sound.tuned_rate(zone),
            f64::from(note.rate),
        )
    };
    let own_step = step(sound.zones.get(own)?);
    let voice = |zone: usize, cents: f64, left: f32, right: f32| UnisonVoice {
        zone,
        ratio: step(&sound.zones[zone]) / own_step * (cents / 1200.0).exp2(),
        left,
        right,
    };
    let (count, voices) = if level == 3 {
        let g = data.centre_gain();
        (
            3,
            [
                voice(own, 0.0, g, g),
                voice(first, cents, strong, weak),
                voice(second, -cents, weak, strong),
            ],
        )
    } else {
        (
            2,
            [
                voice(own, cents, strong, weak),
                voice(first, -cents, weak, strong),
                UnisonVoice::default(),
            ],
        )
    };
    Some(UnisonPlan {
        level,
        count,
        voices,
    })
}

impl SynthLayer {
    /// The Unison voices of a new note and where each starts reading; `start` for every head when
    /// the note has no plan (the default engine, Unison off, a sample without the fields).
    pub(super) fn sample_unison_start(
        &self,
        note: UnisonNote,
        start: f64,
    ) -> (Option<UnisonPlan>, [f64; 4]) {
        let mut positions = [start; 4];
        let found = self
            .sample_sound
            .as_ref()
            .filter(|_| self.sample_pitch_fw && self.sample_unison_fw)
            .and_then(|sound| plan(sound, note).map(|p| (sound, p)));
        let Some((sound, found)) = found else {
            return (None, positions);
        };
        for (pos, voice) in positions.iter_mut().zip(found.voices()) {
            *pos = self.sample_dyn_start(&sound.zones[voice.zone]);
        }
        (Some(found), positions)
    }
}

/// One stereo frame of the plan's voices at `step`, the note's own step of this frame.
#[allow(clippy::too_many_arguments)]
pub(super) fn render(
    v: &mut SynthVoice,
    sound: &SynthSampleSound,
    plan: &UnisonPlan,
    kernels: &SincKernelSet,
    step: f64,
    gain: f32,
    kernel: Option<usize>,
    deemphasis: bool,
    loop_rate: Option<f32>,
) -> (f32, f32) {
    let heads = loop_rate.map(|rate| (&mut v.loop_heads, rate));
    let positions = &mut v.uni_sample_pos;
    let (out, alive) = mix(
        sound, plan, positions, kernels, step, gain, kernel, deemphasis, heads,
    );
    v.active &= alive;
    // Keep the dry head with the first voice, so turning Unison off continues the recording.
    v.sample_pos = v.uni_sample_pos[0];
    out
}

/// The plan's voices read at `positions` and advanced, mixed; `false` once none of them plays.
#[allow(clippy::too_many_arguments)]
pub(super) fn mix(
    sound: &SynthSampleSound,
    plan: &UnisonPlan,
    positions: &mut [f64; 4],
    kernels: &SincKernelSet,
    step: f64,
    gain: f32,
    kernel: Option<usize>,
    deemphasis: bool,
    mut heads: Option<(&mut [LoopHead; 4], f32)>,
) -> ((f32, f32), bool) {
    let mut acc = (0.0f32, 0.0f32);
    let mut any_alive = false;
    for (k, (voice, pos)) in plan.voices().iter().zip(positions.iter_mut()).enumerate() {
        let Some(zone) = sound.zones.get(voice.zone) else {
            continue;
        };
        let mut alive = true;
        let (l, r) = SynthLayer::render_sample_zone_stereo(
            kernels,
            zone,
            pos,
            step * voice.ratio,
            &mut alive,
            kernel,
            deemphasis,
            heads.as_mut().map(|(heads, rate)| HeadAt {
                head: &mut heads[k],
                rate: *rate,
            }),
        );
        any_alive |= alive;
        acc.0 += l * gain * voice.left;
        acc.1 += r.unwrap_or(l) * gain * voice.right;
    }
    (acc, any_alive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_without_the_fields_or_a_setting_of_zero_has_no_plan() {
        let sound = SynthSampleSound::new_synthetic("P", 60, &[0.0; 64], 48_000.0, None, 0);
        let note = |level| UnisonNote {
            key: 60,
            pitch_key: 60,
            velocity: Some(100),
            level,
            rate: 48_000.0,
        };
        assert_eq!(plan(&sound, note(3)), None);
        let mut with = sound;
        with.unison = Some(crate::cbin::SampleUnison {
            keys: [[60; 4]; 128],
            width: [70; 3],
            centre_q20: 1 << 19,
        });
        assert_eq!(plan(&with, note(0)), None);
        // one zone only: every voice of the plan is that zone
        let three = plan(&with, note(3)).unwrap();
        assert_eq!(three.voices().len(), 3);
        assert!(three.voices().iter().all(|v| v.zone == 0));
        assert_eq!(three.voices()[0].left, 0.5);
    }
}
