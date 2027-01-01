//! The change of octave slot of a Mono / Legato sample voice (`sample_follow.rs`): where the new
//! slot reads and how the old one fades (`docs/research/synth-sample-slot-fade.md`).

use super::fw_fm::voice::F_SY;
use super::sample_dyn::start_in;
use super::sample_follow::{slot_keys, Ladder};
use super::sample_loop::{HeadAt, LoopHead};
use super::sample_unison::{self, UnisonNote, UnisonPlan};
use super::voice::SynthVoice;
use super::{SynthLayer, SynthSampleSound};
use crate::sinc::SincKernelSet;

/// Share of its change a gain word of the SY moves per frame, so a change of slot takes 215
/// frames (4.95 ms), the old slot down and the new one up in straight lines.
///
/// VERIFIED (LLE, five factory samples, `tools/sample_slot_fade_check.py`): every frame of both
/// ramps but the last steps `0.004651` of the change, 216 frames in all.
///
/// Check: `a_change_of_slot_fades_over_the_ramp_of_the_sy`.
const SLOT_RAMP_PER_FRAME: f64 = 0.004_651;
/// Length of that ramp in seconds.
const FADE_SEC: f64 = 1.0 / (SLOT_RAMP_PER_FRAME * F_SY);

/// What a voice's octave slots have read, kept by the layer beside the voice (TD-05: the voice
/// stays under its size budget).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SlotReads {
    /// SY frames since note on.
    pub age: f64,
    /// Where each octave slot that has played was left.
    pub left: [Option<SlotRead>; 4],
}

/// The read positions of a slot when it went silent.
#[derive(Debug, Clone, Copy)]
pub(super) struct SlotRead {
    /// `SampleFollow::age` when its ramp ends.
    pub at: f64,
    pub pos: f64,
    pub heads: [f64; 4],
}

impl SlotRead {
    /// `pos` of this slot at `age`: a silent slot reads one source frame per SY frame.
    fn idle(&self, pos: f64, age: f64) -> f64 {
        pos + (age - self.at).max(0.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Fade {
    zone: usize,
    pos: f64,
    step: f64,
    left: u32,
    len: u32,
    /// The loop state of the heads it leaves.
    heads: [LoopHead; 4],
    /// The Unison voices and read positions the fade leaves, when the voice plays them.
    unison: Option<(UnisonPlan, [f64; 4])>,
}

/// Moves the voice to the zone of `slot` and fades the old one out. A slot that has not played
/// is as far past its zone's start as SY frames have passed since note on; one that has, as far
/// past where it was left.
///
/// VERIFIED (LLE): the step word of a silent slot is one source frame per frame
/// (`tools/sample_slot_fade_check.py`). ASSUMED: the zone's start includes the Fast Atk offset,
/// and a slot left goes on from where its ramp ends.
///
/// Check: `a_slot_that_has_not_played_has_read_since_note_on`.
#[allow(clippy::too_many_arguments)]
pub(super) fn switch_zone(
    v: &mut SynthVoice,
    reads: &mut SlotReads,
    sound: &SynthSampleSound,
    ladder: Ladder,
    slot: usize,
    uni_level: usize,
    rate: f32,
    ratio: f64,
) {
    let Some(old) = v.sample_zone_idx else { return };
    let key = slot_keys(ladder.key)[slot];
    let Some(new) = sound.zone_for(key, ladder.velocity) else {
        return;
    };
    // Under the firmware's Unison the new slot brings its own neighbour zones.
    let next = v.sample_unison.and_then(|old| {
        let note = UnisonNote {
            key,
            pitch_key: i32::from(ladder.key) + ladder.semis,
            velocity: ladder.velocity,
            level: old.level,
            rate,
        };
        sample_unison::plan(sound, note).map(|new| (old, new))
    });
    // The plan that sounds now, and the one that replaces it.
    let playing = next.filter(|(old, _)| usize::from(old.level) == uni_level);
    let len = (FADE_SEC * f64::from(rate)).max(1.0) as u32;
    v.sample_follow.fade = Some(Fade {
        zone: old,
        pos: v.sample_pos,
        step: v.sample_step,
        left: len,
        len,
        heads: v.loop_heads,
        unison: playing.map(|(plan, _)| (plan, v.uni_sample_pos)),
    });
    // Remember where the slot is left, then place the new one.
    let age = reads.age;
    // the slot left plays its ramp at the new pitch
    let run = v.sample_step * ratio * f64::from(len);
    let mut heads = v.uni_sample_pos;
    for (k, pos) in heads.iter_mut().enumerate() {
        let voice = playing.and_then(|(a, _)| a.voices().get(k).copied());
        *pos += run * voice.map_or(1.0, |v| v.ratio);
    }
    reads.left[ladder.slot] = Some(SlotRead {
        at: age + 1.0 / SLOT_RAMP_PER_FRAME,
        pos: v.sample_pos + run,
        heads,
    });
    let was = reads.left[slot];
    let start = |z: usize| start_in(&sound.zones[z], ladder.fast_atk, true);
    if new != old {
        let zone = &sound.zones[new];
        v.sample_zone_idx = Some(new);
        v.sample_step = crate::sinc::step_join::output_step(
            i32::from(ladder.key) + ladder.semis,
            i32::from(zone.root_key),
            sound.tuned_rate(zone),
            f64::from(rate),
        ) * f64::from(ladder.cents / 1200.0).exp2();
    }
    v.sample_pos = was.map_or_else(|| start(new) + age, |r| r.idle(r.pos, age));
    for (k, pos) in v.uni_sample_pos.iter_mut().enumerate() {
        // A head without a voice of the sounding plan reads the main zone.
        let own = playing.and_then(|(_, b)| b.voices().get(k).map(|v| v.zone));
        *pos = was.map_or_else(
            || start(own.unwrap_or(new)) + age,
            |r| r.idle(r.heads[k], age),
        );
    }
    if let Some((_, new)) = next {
        v.sample_unison = Some(new);
    }
    // Every head that changed zone takes that zone's loop state.
    for k in 0..v.loop_heads.len() {
        let own = playing.and_then(|(a, b)| Some((*a.voices().get(k)?, *b.voices().get(k)?)));
        let (from, to) = own.map_or((old, new), |(a, b)| (a.zone, b.zone));
        if from != to {
            let pos = if k == 0 && own.is_none() {
                v.sample_pos
            } else {
                v.uni_sample_pos[k]
            };
            v.loop_heads[k].enter(&sound.zones[to], pos);
        }
    }
}

/// Mixes the zone a voice has just left into its output `new`, until the fade ends. `factor` is the
/// step factor of this frame and `gain` the Unison gain. The fade is linear over `FADE_SEC`
/// ([`SLOT_RAMP_PER_FRAME`]); under Unison the old voices keep their own zones and pan, and the
/// same ramp is ASSUMED for them.
#[allow(clippy::too_many_arguments)]
pub(super) fn fade_out_old(
    v: &mut SynthVoice,
    sound: &SynthSampleSound,
    kernels: &SincKernelSet,
    new: (f32, Option<f32>),
    factor: f64,
    gain: f32,
    kernel: Option<usize>,
    deemphasis: bool,
    loop_rate: Option<f32>,
) -> (f32, Option<f32>) {
    let Some(mut fade) = v.sample_follow.fade else {
        return new;
    };
    let mut alive = true;
    let step = fade.step * factor;
    let old = if let Some((plan, positions)) = &mut fade.unison {
        let ((l, r), playing) = sample_unison::mix(
            sound,
            plan,
            positions,
            kernels,
            step,
            gain,
            kernel,
            deemphasis,
            loop_rate.map(|rate| (&mut fade.heads, rate)),
            v.sample_map_law,
        );
        alive = playing;
        (l, Some(r))
    } else {
        sound.zones.get(fade.zone).map_or((0.0, None), |zone| {
            let zg = super::sample_level::zone_gain(zone, v.sample_map_law);
            let (l, r) = SynthLayer::render_sample_zone_stereo(
                kernels,
                zone,
                &mut fade.pos,
                step,
                &mut alive,
                kernel,
                deemphasis,
                loop_rate.map(|rate| HeadAt {
                    head: &mut fade.heads[0],
                    rate,
                }),
            );
            (l * zg, r.map(|r| r * zg))
        })
    };
    let g = fade.left as f32 / fade.len as f32;
    fade.left -= 1;
    v.sample_follow.fade = (fade.left > 0 && alive).then_some(fade);
    let mix = |a: f32, b: f32| a + g * (b - a);
    let right = (new.1.is_some() || old.1.is_some())
        .then(|| mix(new.1.unwrap_or(new.0), old.1.unwrap_or(old.0)));
    (mix(new.0, old.0), right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_slot_reads_one_source_frame_per_sy_frame_from_where_it_was_left() {
        let left = SlotRead {
            at: 100.0,
            pos: 40.0,
            heads: [0.0; 4],
        };
        assert_eq!(left.idle(left.pos, 250.0), 190.0);
        // gone back to during its ramp: from where the ramp would have ended
        assert_eq!(left.idle(left.pos, 90.0), 40.0);
    }

    #[test]
    fn the_zone_left_fades_from_full_to_nothing() {
        let sound = SynthSampleSound::new_synthetic("Old", 60, &[0.5; 4096], 48_000.0, None, 0);
        let kernels = SynthLayer::new(48_000.0).sinc_kernels;
        let mut v = SynthVoice::default();
        v.sample_follow.fade = Some(Fade {
            zone: 0,
            pos: 64.0,
            step: 1.0,
            left: 480,
            len: 480,
            heads: Default::default(),
            unison: None,
        });
        let out: Vec<f32> = (0..481)
            .map(|_| {
                fade_out_old(
                    &mut v,
                    &sound,
                    &kernels,
                    (-0.5, None),
                    1.0,
                    1.0,
                    None,
                    false,
                    None,
                )
                .0
            })
            .collect();
        assert!((out[0] - 0.5).abs() < 0.01, "{}", out[0]);
        assert!(out[240].abs() < 0.01, "{}", out[240]);
        assert_eq!(out[480], -0.5);
        assert!(v.sample_follow.fade.is_none());
    }
}
