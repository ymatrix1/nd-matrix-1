//! `sample_pitch_fw`: glide, legato and vibrato on a `SAMPLES` layer, and the octave slots of
//! Mono / Legato (`sample_follow.rs`).

use super::*;
use crate::sinc::step_join::output_step;
use std::sync::Arc;

const SR: f32 = 48_000.0;

/// Four zones rooted an octave apart, long enough that no test reaches their end.
fn octaves() -> Arc<SynthSampleSound> {
    let pcm: Vec<f32> = (0..200_000).map(|i| (i as f32 / 32.0).sin()).collect();
    let mut sound = SynthSampleSound::new_synthetic("Octaves", 48, &pcm, SR, None, 0);
    let first = sound.zones[0].clone();
    sound.zones = [48u8, 60, 72, 84]
        .iter()
        .map(|&root| {
            let mut zone = first.clone();
            zone.root_key = root;
            zone.key_low = if root == 48 { 0 } else { root - 6 };
            zone.key_high = if root == 84 { 127 } else { root + 5 };
            zone
        })
        .collect();
    Arc::new(sound)
}

fn layer(fw: bool) -> SynthLayer {
    let mut s = SynthLayer::new(SR);
    s.osc_mode = SynthOscMode::Sample;
    s.sample_pitch_fw = fw;
    // the opt-in octave slots and neighbour Unison, which most tests here are about
    s.sample_slots_fw = true;
    s.sample_unison_fw = true;
    s.load_sample(Some(octaves()));
    s
}

fn legato(fw: bool) -> SynthLayer {
    let mut s = layer(fw);
    s.mono = true;
    s.legato = true;
    s
}

fn render(s: &mut SynthLayer, frames: usize) {
    for _ in 0..frames {
        s.render_frame();
    }
}

/// Zone and source frames the first voice advances in one output frame.
fn playing(s: &mut SynthLayer) -> (usize, f64) {
    let before = s.voices[0].sample_pos;
    s.render_frame();
    let v = &s.voices[0];
    (v.sample_zone_idx.unwrap(), v.sample_pos - before)
}

fn near(got: f64, want: f64) {
    assert!((got / want - 1.0).abs() < 3e-3, "{got} vs {want}");
}

#[test]
fn a_legato_note_moves_the_pitch_and_up_to_six_semitones_keeps_the_zone() {
    let mut s = legato(true);
    s.note_on(48, 100);
    render(&mut s, 100);
    s.note_on(54, 100);
    let (zone, step) = playing(&mut s);
    assert_eq!(zone, 0);
    near(
        step,
        output_step(48, 48, f64::from(SR), f64::from(SR)) * 2f64.sqrt(),
    );
}

#[test]
fn past_six_semitones_a_legato_note_plays_the_zone_of_the_next_octave() {
    let mut s = legato(true);
    s.note_on(48, 100);
    render(&mut s, 1000);
    s.note_on(60, 100);
    render(&mut s, 1);
    assert_eq!(s.voices[0].sample_zone_idx, Some(1));
    let (zone, step) = playing(&mut s);
    assert_eq!(zone, 1);
    near(step, output_step(60, 60, f64::from(SR), f64::from(SR)));
    // Back down, the first zone again.
    s.note_off(60);
    assert_eq!(playing(&mut s).0, 0);
}

#[test]
fn a_mono_glide_starts_on_the_old_pitch_and_crosses_to_the_new_zone() {
    let mut s = layer(true);
    s.mono = true;
    s.glide_sec = 0.1;
    s.note_on(48, 100);
    render(&mut s, 10);
    s.note_on(72, 100);
    let (zone, step) = playing(&mut s);
    assert_eq!(zone, 0, "the glide starts at 48");
    near(step, 1.0);
    render(&mut s, 24_000);
    let (zone, step) = playing(&mut s);
    assert_eq!(zone, 2);
    near(step, output_step(72, 72, f64::from(SR), f64::from(SR)));
}

#[test]
fn vibrato_moves_the_step_of_a_sample_voice() {
    let mut s = layer(true);
    s.vibrato_mode = VibratoMode::On;
    s.fw_vibrato_law = false; // the depth in cents as stored
    s.vibrato_depth_cents = 50.0;
    s.vibrato_rate_hz = 5.0;
    s.note_on(60, 100);
    let steps: Vec<f64> = (0..9600).map(|_| playing(&mut s).1).collect();
    let (lo, hi) = steps
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), &x| (l.min(x), h.max(x)));
    near(hi / lo, 2f64.powf(100.0 / 1200.0));
}

#[test]
fn coarse_tune_picks_the_slot_of_a_single_legato_note() {
    let mut s = legato(true);
    s.pitch_cents = 700.0;
    s.note_on(60, 100);
    let (zone, step) = playing(&mut s);
    assert_eq!(zone, 2, "67 is nearest to the octave of 72");
    near(step, output_step(67, 72, f64::from(SR), f64::from(SR)));
}

#[test]
fn unison_copies_move_to_the_new_slot_with_the_voice() {
    let mut s = legato(true);
    s.unison = 2;
    s.note_on(48, 100);
    render(&mut s, 1000);
    s.note_on(60, 100);
    render(&mut s, 1000);
    let v = &s.voices[0];
    assert_eq!(v.sample_zone_idx, Some(1));
    for pos in &v.uni_sample_pos[..2] {
        // Silent for 1000 output frames (904 SY frames), then 1000 frames at its own pitch.
        assert!((*pos / 1904.0 - 1.0).abs() < 0.03, "{pos}");
    }
}

#[test]
fn without_the_switch_the_step_and_zone_stay_those_of_the_first_note() {
    let mut s = legato(false);
    s.vibrato_mode = VibratoMode::On;
    s.fw_vibrato_law = false; // the depth in cents as stored
    s.vibrato_depth_cents = 50.0;
    s.note_on(48, 100);
    let first = playing(&mut s);
    render(&mut s, 100);
    s.note_on(72, 100);
    for _ in 0..4800 {
        let (zone, step) = playing(&mut s);
        assert_eq!(zone, first.0);
        assert!((step - first.1).abs() < 1e-9, "{step}");
    }
}

/// [`octaves`] with a sustain loop per zone, the second starting later than the first.
fn looped_octaves() -> Arc<SynthSampleSound> {
    let mut sound = (*octaves()).clone();
    for (zone, (ls, le)) in sound.zones.iter_mut().zip([
        (1_000, 2_000),
        (5_000, 6_000),
        (5_000, 6_000),
        (5_000, 6_000),
    ]) {
        zone.loop_start = Some(ls);
        zone.loop_end = Some(le);
    }
    Arc::new(sound)
}

#[test]
fn a_zone_switch_starts_the_loop_state_of_the_new_zone() {
    let mut s = legato(true);
    s.sample_loop_fw = true;
    s.load_sample(Some(looped_octaves()));
    s.note_on(48, 100);
    render(&mut s, 3_000);
    assert_ne!(s.voices[0].loop_heads[0], Default::default(), "it wrapped");
    s.note_on(60, 100);
    s.render_frame();
    let v = &s.voices[0];
    assert_eq!(v.sample_zone_idx, Some(1));
    assert!(v.sample_pos < 5_000.0, "{}", v.sample_pos);
    // below its own loop start the new zone has not wrapped: the taps read the recording
    assert_eq!(v.loop_heads[0], Default::default());
}

#[test]
fn the_kernel_follows_the_layer_octave_only_with_the_firmware_law() {
    for (fw, octave, kernel) in [(true, 0, 2), (true, 1, 3), (true, -2, 0), (false, 1, 2)] {
        let mut s = layer(fw);
        s.octave_offset = octave;
        s.note_on(60, 100);
        assert_eq!(
            s.sample_voice_steps()[0].kernel,
            kernel,
            "fw {fw}, octave {octave}"
        );
    }
}

#[test]
fn the_shifted_kernel_reaches_the_rendered_samples() {
    let play = |by_key: bool| {
        let mut s = layer(true);
        s.sample_kernel_by_key = by_key;
        s.octave_offset = 2;
        s.note_on(60, 100);
        (0..256).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
    };
    // Key 84 takes kernel 4; the ratio rule of `by_key == false` does not.
    assert_ne!(play(true), play(false));
}

#[test]
fn a_legato_note_keeps_the_kernel_of_the_first_note() {
    let mut s = legato(true);
    s.note_on(48, 100);
    s.note_on(72, 100);
    assert_eq!(s.sample_voice_steps()[0].kernel, 1);
}

#[test]
fn the_fine_tune_of_the_sample_raises_the_step_only_with_the_firmware_law() {
    for (fw, factor) in [(true, (40.0f64 / 3072.0).exp2()), (false, 1.0)] {
        let step = |fine_tune: i32| {
            let mut sound = (*octaves()).clone();
            sound.fine_tune = fine_tune;
            let mut s = layer(fw);
            s.load_sample(Some(Arc::new(sound)));
            s.note_on(60, 100);
            playing(&mut s).1
        };
        let got = step(40) / step(0);
        assert!((got - factor).abs() < 5e-4, "fw {fw}: {got}");
    }
}

/// The default (no `--sample-octave-slots-fw`) keeps a Legato voice on its zone and moves its pitch.
#[test]
fn without_the_slots_switch_a_legato_note_keeps_its_zone_and_moves_the_step() {
    let mut s = legato(true);
    s.sample_slots_fw = false;
    s.note_on(48, 100);
    render(&mut s, 100);
    let (zone, pos) = (s.voices[0].sample_zone_idx, s.voices[0].sample_pos);
    s.note_on(60, 100);
    render(&mut s, 2_000);
    assert_eq!(s.voices[0].sample_zone_idx, zone, "no slot change");
    assert!(s.voices[0].sample_pos - pos > 1.5 * 2_000.0 * s.voices[0].sample_step);
}

/// SY frames per output frame at the test rate.
const SY_PER_FRAME: f64 = 43_402.343_75 / 48_000.0;

#[test]
fn a_slot_that_has_not_played_has_read_since_note_on() {
    // Held on 54 the voice plays zone 0 faster than its recording; the silent slot of 60 does not
    // care: one source frame per SY frame, whatever the pitch.
    for (key, next) in [(48, 1), (54, 2)] {
        let mut s = legato(true);
        s.note_on(key, 100);
        render(&mut s, 1000);
        s.note_on(key + 12, 100);
        render(&mut s, 1);
        let v = &s.voices[0];
        assert_eq!(v.sample_zone_idx, Some(next));
        // less the one step of its own the frame of the change takes
        near(v.sample_pos - v.sample_step, 1001.0 * SY_PER_FRAME);
    }
}

#[test]
fn a_slot_gone_back_to_goes_on_from_where_it_was_left() {
    let mut s = legato(true);
    s.note_on(48, 100);
    render(&mut s, 1000);
    s.note_on(60, 100);
    let left = s.voices[0].sample_pos;
    render(&mut s, 2000);
    s.note_off(60);
    render(&mut s, 1);
    let v = &s.voices[0];
    assert_eq!(v.sample_zone_idx, Some(0));
    // The ramp of 237 frames at the new pitch, an octave up, then one source frame per SY frame.
    let ramp = (48_000.0 / (0.004_651 * 43_402.343_75)) as u32;
    let silent = 2001.0 * SY_PER_FRAME - 1.0 / 0.004_651;
    near(
        v.sample_pos - v.sample_step,
        left + 2.0 * f64::from(ramp) + silent,
    );
}

#[test]
fn a_change_of_slot_fades_over_the_ramp_of_the_sy() {
    let mut s = legato(true);
    s.note_on(48, 100);
    render(&mut s, 100);
    s.note_on(60, 100);
    let fading = |s: &SynthLayer| s.voices[0].sample_follow.fading();
    let frames = (0..2000)
        .take_while(|_| {
            s.render_frame();
            fading(&s)
        })
        .count();
    // 215 SY frames are 4.95 ms: 237 output frames at 48 kHz, the last one ends the fade.
    assert_eq!(frames, 236);
}

#[test]
fn a_new_note_on_a_used_voice_starts_its_slots_clean() {
    let mut s = legato(true);
    let play = |s: &mut SynthLayer| {
        s.note_on(48, 100);
        render(s, 1000);
        s.note_on(60, 100);
        render(s, 1);
        let v = &s.voices[0];
        v.sample_pos - v.sample_step
    };
    let first = play(&mut s);
    s.note_off(60);
    s.note_off(48);
    render(&mut s, 200_000);
    assert!(!s.voices[0].active, "voice freed");
    let second = play(&mut s);
    near(second, first);
}
