//! How a `SAMPLES` voice follows its pitch after note on, with `sample_pitch_fw`: glide, legato and
//! vibrato move the playback step, and a Mono / Legato voice moves between octave slots.
//!
//! VERIFIED (LLE, `tools/sample_follow_check.py`, `docs/research/sample-pitch-census.md`): a
//! Legato note sends the SY chip nothing new, only the pitch of the voice moves; Mono and Legato
//! load four zones an octave apart at note on and play the one nearest the sounding pitch.

use super::sample_dyn::start_in;
use super::sample_loop::{HeadAt, LoopHead};
use super::sample_unison::{self, UnisonNote, UnisonPlan};
use super::voice::SynthVoice;
use super::{SynthLayer, SynthSampleSound};
use crate::sinc::SincKernelSet;

/// Crossfade when the slot changes, seconds. ASSUMED linear; the LLE has both slots running for
/// 8 to 12 ms around a change.
const FADE_SEC: f32 = 0.010;

/// The keys whose zones a Mono / Legato voice loads for a note on `key` (layer octave included):
/// the pitch class in the four octaves from MIDI 48, and a key outside `48..96` takes the end of
/// the ladder on its side.
///
/// VERIFIED (LLE, `tools/sample_follow_check.py`): first keys 30, 36, 48, 55, 96 and 100 of one
/// program.
pub(super) fn slot_keys(key: u8) -> [u8; 4] {
    let pc = key % 12;
    if key < 48 {
        [key, key + 12, key + 24, 84 + pc]
    } else if key < 96 {
        [48 + pc, 60 + pc, 72 + pc, 84 + pc]
    } else {
        [key - 36, key - 24, key - 12, key]
    }
}

/// The slot a voice plays `above` semitones over its first slot's key: the nearest octave, a
/// half-way pitch (6 semitones) staying in the lower one.
///
/// VERIFIED (LLE, `tools/sample_follow_check.py`): `+6` stays and `+7` moves, on held notes up
/// and down with no hysteresis, and on an upward glide.
pub(super) fn slot_of(above: f32) -> usize {
    // The margin keeps a computed 6.0000005 on the lower slot.
    ((above - 6.001) / 12.0).ceil().clamp(0.0, 3.0) as usize
}

/// What a sounding sample voice needs to follow its pitch. The default keeps the note-on step.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SampleFollow {
    /// Pitch in Hz that `sample_step` stands for; `0` = the step does not move.
    pub ref_hz: f32,
    /// The key the SY kernel was picked by at note on, layer octave included; `None` without
    /// `sample_pitch_fw`, where the struck note picks it.
    ///
    /// VERIFIED (run, `docs/research/synth-sample-kernel-rule.md` section 13): the ARM stores
    /// note + Octave Shift + transpose as the voice key and the kernel follows it. A Legato note
    /// sends the SY nothing new (`sample-pitch-census.md` section 8), so the kernel stays.
    /// Checks: `the_kernel_follows_the_layer_octave_only_with_the_firmware_law`,
    /// `a_legato_note_keeps_the_kernel_of_the_first_note`.
    key: Option<u8>,
    /// Mono / Legato only.
    pub ladder: Option<Ladder>,
    fade: Option<Fade>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Ladder {
    /// Key of the first note, layer octave included: the ladder and the pitch count from it.
    pub key: u8,
    /// Coarse tune in semitones (it picks the slot) and fine tune in cents (it does not).
    pub semis: i32,
    pub cents: f32,
    /// Velocity the zones are picked with (`SynthSampleSound::zone_for`).
    pub velocity: Option<u8>,
    /// Fast Atk as the note started: each zone is read from its own start.
    pub fast_atk: bool,
    pub slot: usize,
}

#[derive(Debug, Clone, Copy)]
struct Fade {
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

impl Ladder {
    /// The slot for a voice whose pitch is `ratio` times that of its first note.
    fn slot_at(&self, ratio: f32) -> usize {
        let moved = if ratio == 1.0 {
            0.0
        } else {
            12.0 * ratio.log2()
        };
        let above = i32::from(self.key) + self.semis - i32::from(slot_keys(self.key)[0]);
        slot_of(above as f32 + moved)
    }
}

impl SampleFollow {
    /// The state of a new voice: `target_hz` is the pitch its step is computed for, `start_hz` the
    /// pitch it sounds first (a glide starts away from the target).
    pub fn new(target_hz: f32, start_hz: f32, ladder: Option<Ladder>) -> Self {
        let ladder = ladder.map(|l| Ladder {
            slot: l.slot_at(start_hz / target_hz),
            ..l
        });
        Self {
            ref_hz: target_hz,
            key: None,
            ladder,
            fade: None,
        }
    }

    /// The same state for a voice whose SY key is `key`.
    pub fn with_key(self, key: u8) -> Self {
        Self {
            key: Some(key),
            ..self
        }
    }

    /// The key that picks the interpolation kernel of a voice struck as `note` (transpose
    /// included).
    pub fn kernel_key(&self, note: u8) -> u8 {
        self.key.unwrap_or(note)
    }

    /// The key whose zone the voice starts on.
    pub fn zone_key(&self, key: u8) -> u8 {
        self.ladder.map_or(key, |l| slot_keys(l.key)[l.slot])
    }
}

/// Moves `v` to the slot of its present pitch and returns the factor of its step: present pitch
/// over `ref_hz`, times the vibrato ratio `vib`. `1.0` when the voice does not follow. `uni_level`
/// is the layer's Unison setting now: a plan made for another one does not sound.
pub(super) fn advance(
    v: &mut SynthVoice,
    sound: &SynthSampleSound,
    vib: f32,
    uni_level: usize,
    rate: f32,
) -> f64 {
    let follow = v.sample_follow;
    if follow.ref_hz <= 0.0 {
        return 1.0;
    }
    let ratio = v.freq_hz / follow.ref_hz;
    if let Some(ladder) = follow.ladder {
        let slot = ladder.slot_at(ratio);
        if slot != ladder.slot {
            v.sample_follow.ladder = Some(Ladder { slot, ..ladder });
            switch_zone(v, sound, ladder, slot, uni_level, rate);
        }
    }
    f64::from(ratio) * f64::from(vib)
}

/// Continues the voice on the zone of `slot`, as far past the new zone's start as the old one is
/// past its own (ASSUMED: the four slots start together at note on), and fades the old zone out.
fn switch_zone(
    v: &mut SynthVoice,
    sound: &SynthSampleSound,
    ladder: Ladder,
    slot: usize,
    uni_level: usize,
    rate: f32,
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
    // A slot may keep the zone and still change the neighbours; fade out whatever changes.
    if new != old || playing.is_some_and(|(old, new)| !old.same_zones(&new)) {
        let len = (FADE_SEC * rate).max(1.0) as u32;
        v.sample_follow.fade = Some(Fade {
            zone: old,
            pos: v.sample_pos,
            step: v.sample_step,
            left: len,
            len,
            heads: v.loop_heads,
            unison: playing.map(|(plan, _)| (plan, v.uni_sample_pos)),
        });
    }
    let start = |z: usize| start_in(&sound.zones[z], ladder.fast_atk, true);
    let mut scale = 1.0;
    if new != old {
        let zone = &sound.zones[new];
        let step = crate::sinc::step_join::output_step(
            i32::from(ladder.key) + ladder.semis,
            i32::from(zone.root_key),
            sound.tuned_rate(zone),
            f64::from(rate),
        ) * f64::from(ladder.cents / 1200.0).exp2();
        scale = step / v.sample_step;
        v.sample_zone_idx = Some(new);
        v.sample_step = step;
    }
    // The same time past the start of `to` as `pos` is past the start of `from`.
    let moved = |pos: f64, from: usize, to: usize, ratio: f64| {
        (start(to) + (pos - start(from)) * scale * ratio).max(0.0)
    };
    v.sample_pos = moved(v.sample_pos, old, new, 1.0);
    for (k, pos) in v.uni_sample_pos.iter_mut().enumerate() {
        // A head without a voice of the sounding plan reads the main zone.
        let own = playing.and_then(|(a, b)| Some((*a.voices().get(k)?, *b.voices().get(k)?)));
        *pos = match own {
            Some((a, b)) => moved(*pos, a.zone, b.zone, b.ratio / a.ratio),
            None => moved(*pos, old, new, 1.0),
        };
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
/// step factor of this frame and `gain` the Unison gain. The fade is linear over `FADE_SEC`, its
/// shape ASSUMED; under Unison the old voices keep their own zones and pan.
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
        );
        alive = playing;
        (l, Some(r))
    } else {
        sound.zones.get(fade.zone).map_or((0.0, None), |zone| {
            SynthLayer::render_sample_zone_stereo(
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
            )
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
    fn slot_keys_are_those_the_arm_loads() {
        // Zone words of the LLE, per first key (`tools/sample_follow_check.py`).
        assert_eq!(slot_keys(48), [48, 60, 72, 84]);
        assert_eq!(slot_keys(72), [48, 60, 72, 84]);
        assert_eq!(slot_keys(55), [55, 67, 79, 91]);
        assert_eq!(slot_keys(36), [36, 48, 60, 84]);
        assert_eq!(slot_keys(30), [30, 42, 54, 90]);
        assert_eq!(slot_keys(96), [60, 72, 84, 96]);
        assert_eq!(slot_keys(100), [64, 76, 88, 100]);
    }

    #[test]
    fn a_slot_changes_past_six_semitones_and_stays_on_the_ladder() {
        for (above, slot) in [
            (-30.0, 0),
            (0.0, 0),
            (6.0, 0),
            (6.33, 1),
            (7.0, 1),
            (18.0, 1),
            (19.0, 2),
            (30.0, 2),
            (31.0, 3),
            (60.0, 3),
        ] {
            assert_eq!(slot_of(above), slot, "{above}");
        }
    }

    fn ladder(key: u8, semis: i32) -> Ladder {
        Ladder {
            key,
            semis,
            cents: 0.0,
            velocity: Some(100),
            fast_atk: false,
            slot: 0,
        }
    }

    #[test]
    fn a_new_voice_takes_the_slot_of_the_pitch_it_starts_on() {
        // A glide from 48 to 72 starts on the zone of 48; without it the zone of 72.
        let a = 2.0f32.powi(2);
        let glide = SampleFollow::new(100.0 * a, 100.0, Some(ladder(72, 0)));
        assert_eq!(glide.zone_key(72), 48);
        let jump = SampleFollow::new(100.0, 100.0, Some(ladder(72, 0)));
        assert_eq!(jump.zone_key(72), 72);
        // Coarse +7 counts: a note on 60 plays the zone of 72, as in the LLE.
        let tuned = SampleFollow::new(100.0, 100.0, Some(ladder(60, 7)));
        assert_eq!(tuned.zone_key(60), 72);
        assert_eq!(SampleFollow::default().zone_key(60), 60);
    }

    #[test]
    fn a_voice_without_a_reference_pitch_keeps_its_step() {
        let sound = SynthSampleSound::new_synthetic("Held", 60, &[0.0; 64], 48_000.0, None, 0);
        let mut v = SynthVoice {
            freq_hz: 880.0,
            ..SynthVoice::default()
        };
        assert_eq!(advance(&mut v, &sound, 1.5, 0, 48_000.0), 1.0);
        v.sample_follow = SampleFollow::new(440.0, 440.0, None);
        assert_eq!(advance(&mut v, &sound, 1.0, 0, 48_000.0), 2.0);
        assert_eq!(advance(&mut v, &sound, 1.5, 0, 48_000.0), 3.0);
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
