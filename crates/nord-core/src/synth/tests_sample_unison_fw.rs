//! Unison of a `SAMPLES` layer as the firmware plays it (`sample_unison.rs`,
//! [synth-sample-unison](../../../../docs/research/synth-sample-unison.md)).

use super::sample_unison::{plan, UnisonNote};
use super::test_util::render_n;
use super::*;
use crate::cbin::SampleUnison;
use std::sync::Arc;

const RATE: f32 = 48_000.0;

/// Zones on the roots 58 to 62, one key each (the ends take the rest), and the neighbour keys
/// `[key - 1, key + 1, key, key + 1]`, so every note has a zone below and above.
fn sound(width: [u8; 3], unison: bool) -> Arc<SynthSampleSound> {
    let zones = (58..=62u8)
        .map(|root| {
            let pcm: Vec<f32> = (0..8192)
                .map(|i| 0.3 * (i as f32 * 0.01 * f32::from(root - 56)).sin())
                .collect();
            let mut z = SynthSampleSound::new_synthetic("Z", root, &pcm, RATE, None, 0)
                .zones
                .remove(0);
            z.key_low = if root == 58 { 0 } else { root };
            z.key_high = if root == 62 { 127 } else { root };
            z
        })
        .collect();
    let mut keys = [[0u8; 4]; 128];
    for (k, entry) in keys.iter_mut().enumerate() {
        let k = k as u8;
        *entry = [k.saturating_sub(1), k + 1, k, k + 1];
    }
    let mut s = SynthSampleSound::from_zones("U", zones);
    s.unison = unison.then_some(SampleUnison {
        keys,
        width,
        detune_raw: crate::cbin::sample_unison::DEFAULT_DETUNE_RAW,
        centre_q20: 0x0804DD,
    });
    Arc::new(s)
}

fn layer(sound: Arc<SynthSampleSound>, level: u8, fw: bool) -> SynthLayer {
    let mut s = SynthLayer::new(RATE);
    s.osc_mode = SynthOscMode::Sample;
    s.unison = level;
    s.sample_pitch_fw = fw;
    s.sample_unison_fw = fw;
    s.sample_slots_fw = fw;
    s.load_sample(Some(sound));
    s
}

fn roots(sound: &SynthSampleSound, level: u8, key: u8) -> Vec<(u8, f32, f32)> {
    let note = UnisonNote {
        key,
        pitch_key: i32::from(key),
        velocity: Some(100),
        level,
        rate: RATE,
    };
    plan(sound, note)
        .unwrap()
        .voices()
        .iter()
        .map(|v| (sound.zones[v.zone].root_key, v.left, v.right))
        .collect()
}

#[test]
fn the_voices_take_the_neighbour_zones_and_the_width_of_their_setting() {
    let s = sound([60, 70, 80], true);
    // setting 1: the note's zone and the one above (key `c` is the note itself), 60 % width
    let one = roots(&s, 1, 60);
    assert_eq!(one.len(), 2);
    assert_eq!((one[0].0, one[1].0), (60, 61));
    assert!((one[0].1 - 0.8f32.sqrt()).abs() < 1e-6 && (one[0].2 - 0.2f32.sqrt()).abs() < 1e-6);
    assert_eq!((one[1].1, one[1].2), (one[0].2, one[0].1));
    // setting 2: the same zones, 70 %
    assert!((roots(&s, 2, 60)[0].1 - 0.85f32.sqrt()).abs() < 1e-6);
    // setting 3: a centre voice 6 dB down, then the zones above and below at 80 %
    let three = roots(&s, 3, 60);
    let names: Vec<u8> = three.iter().map(|v| v.0).collect();
    assert_eq!(names, [60, 61, 59]);
    assert!((three[0].1 - 0.501_187).abs() < 1e-5 && three[0].1 == three[0].2);
    assert!((three[1].1 - 0.9f32.sqrt()).abs() < 1e-6 && (three[2].2 - 0.9f32.sqrt()).abs() < 1e-6);
}

#[test]
fn settings_two_and_three_detune_and_a_sample_of_width_zero_does_not() {
    let ratios = |width: [u8; 3], level: u8| {
        let s = sound(width, true);
        let note = UnisonNote {
            key: 60,
            pitch_key: 60,
            velocity: Some(100),
            level,
            rate: RATE,
        };
        let cents: Vec<f64> = plan(&s, note)
            .unwrap()
            .voices()
            .iter()
            .map(|v| 1200.0 * v.ratio.log2())
            .collect();
        cents
    };
    // the partner zones have their own root, so their step ratio brings them to the note's pitch
    assert!(ratios([70; 3], 1)
        .iter()
        .zip([0.0, -100.0])
        .all(|(a, b)| (a - b).abs() < 0.3));
    let two = ratios([70; 3], 2);
    assert!((two[0] - 0.573).abs() < 0.01 && (two[1] + 100.573).abs() < 0.3);
    let three = ratios([70; 3], 3);
    assert!(three[0].abs() < 1e-9 && (three[1] + 98.475).abs() < 0.3);
    assert_eq!(ratios([0; 3], 2)[0], 0.0);
}

#[test]
fn the_default_engine_ignores_the_fields() {
    for level in 1..=3 {
        let play = |unison: bool| {
            let mut s = layer(sound([70; 3], unison), level, false);
            s.note_on(60, 100);
            assert!(s.voices[0].sample_unison.is_none());
            render_n(&mut s, 2_000)
        };
        assert_eq!(play(true), play(false), "setting {level}");
    }
}

#[test]
fn with_the_switch_the_partner_zones_play_and_a_sample_without_fields_keeps_the_copies() {
    let play = |unison: bool, fw: bool| {
        let mut s = layer(sound([70; 3], unison), 3, fw);
        s.note_on(60, 100);
        let out = render_n(&mut s, 2_000);
        (s.voices[0].sample_unison.is_some(), out)
    };
    let (planned, out) = play(true, true);
    assert!(planned);
    assert!(out.iter().any(|f| (f[0] - f[1]).abs() > 0.01), "spread");
    let (copies, without) = play(false, true);
    assert!(!copies);
    assert_ne!(out, without);
}

fn legato(sound: Arc<SynthSampleSound>) -> SynthLayer {
    let mut l = layer(sound, 3, true);
    l.mono = true;
    l.legato = true;
    l
}

/// Roots of the zones the first voice's Unison plays.
fn playing(l: &SynthLayer, sound: &SynthSampleSound) -> Vec<u8> {
    let plan = l.voices[0].sample_unison.unwrap();
    plan.voices()
        .iter()
        .map(|v| sound.zones[v.zone].root_key)
        .collect()
}

#[test]
fn a_legato_note_in_another_slot_brings_its_own_neighbours() {
    let s = sound([70; 3], true);
    let mut l = legato(Arc::clone(&s));
    l.note_on(60, 100);
    assert_eq!(playing(&l, &s), [60, 61, 59]);
    render_n(&mut l, 64);
    l.note_on(48, 100);
    render_n(&mut l, 64);
    assert_eq!(playing(&l, &s), [58, 58, 58]);
    assert_eq!(l.voices[0].sample_zone_idx, Some(0));
}

#[test]
fn a_slot_that_keeps_the_main_zone_still_changes_the_neighbours() {
    // keys 72 and 84 both play the zone of root 62; only 84 has other zones among its neighbours
    let mut s = sound([70; 3], true);
    Arc::get_mut(&mut s).unwrap().unison.as_mut().unwrap().keys[84] = [60, 60, 59, 59];
    let mut l = legato(Arc::clone(&s));
    l.note_on(60, 100);
    render_n(&mut l, 64);
    l.note_on(72, 100);
    render_n(&mut l, 64);
    assert_eq!(playing(&l, &s), [62, 62, 62]);
    l.note_on(84, 100);
    l.render_frame();
    assert_eq!(playing(&l, &s), [62, 59, 60]);
    // the new slot has been silent: every voice of it, the main one too, is as far into its zone
    // as SY frames have passed since note on, plus one step of its own
    let v = &l.voices[0];
    let age = 129.0 * 43_402.343_75 / 48_000.0;
    let plan = v.sample_unison.unwrap();
    for (head, pos) in plan.voices().iter().zip(v.uni_sample_pos) {
        // the voice sounds two octaves above the pitch its step was made for
        let read = pos - 4.0 * v.sample_step * head.ratio;
        assert!((read - age).abs() < 1e-6, "{read} {age}");
    }
}

#[test]
fn neighbours_that_change_under_a_kept_main_zone_fade_out() {
    // as above: keys 72 and 84 share the main zone and differ in their neighbours
    let mut s = sound([70; 3], true);
    Arc::get_mut(&mut s).unwrap().unison.as_mut().unwrap().keys[84] = [60, 60, 59, 59];
    let [mut held, mut moved] = [(); 2].map(|()| {
        let mut l = legato(Arc::clone(&s));
        // the filter would hide a step in the first frames
        l.filter_on = false;
        l.note_on(60, 100);
        render_n(&mut l, 64);
        l.note_on(72, 100);
        render_n(&mut l, 2000);
        l
    });
    moved.note_on(84, 100);
    // the frame of the switch is the first of the fade, all old voices: nothing jumps
    let (a, b) = (0..256)
        .find_map(|_| {
            let pair = (held.render_frame(), moved.render_frame());
            (playing(&moved, &s) != [62, 62, 62]).then_some(pair)
        })
        .expect("the slot changes");
    assert!(
        (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4,
        "{a:?} {b:?}"
    );
}

#[test]
fn a_slot_change_counts_from_the_fast_attack_start_of_each_zone() {
    let mut s = sound([70; 3], true);
    for (i, z) in Arc::get_mut(&mut s).unwrap().zones.iter_mut().enumerate() {
        z.fast_start = Some(500 + 1000 * i);
    }
    // time into the recording of every head that plays, in output frames at the note-on pitch
    let times = |l: &SynthLayer| -> Vec<f64> {
        let v = &l.voices[0];
        let into = |zone: usize, pos: f64, ratio: f64| {
            (pos - s.zones[zone].fast_start.unwrap() as f64) / (v.sample_step * ratio)
        };
        match v.sample_unison.filter(|p| p.level == l.unison) {
            Some(p) => p
                .voices()
                .iter()
                .zip(v.uni_sample_pos)
                .map(|(h, pos)| into(h.zone, pos, h.ratio))
                .collect(),
            None => vec![into(v.sample_zone_idx.unwrap(), v.sample_pos, 1.0)],
        }
    };
    for level in [0, 3] {
        let mut l = legato(Arc::clone(&s));
        l.unison = level;
        l.sample_dynamics = SampleDynamics::FastAtk;
        l.note_on(60, 100);
        render_n(&mut l, 64);
        l.note_on(48, 100);
        l.render_frame();
        assert_eq!(l.voices[0].sample_zone_idx, Some(0));
        // the silent slot read one source frame per SY frame, then one output frame of its own
        let step = l.voices[0].sample_step;
        let age = 65.0 * 43_402.343_75 / 48_000.0;
        for t in times(&l) {
            assert!((t - 1.0) * step - age < 0.01 * age, "unison {level}: {t}");
            assert!(t * step >= age, "unison {level}: {t}");
        }
    }
}

#[test]
fn unison_turned_off_does_not_come_back_in_the_fade() {
    let s = sound([70; 3], true);
    let [mut held, mut moved] = [(); 2].map(|()| {
        let mut l = legato(Arc::clone(&s));
        l.filter_on = false;
        l.note_on(60, 100);
        render_n(&mut l, 2000);
        l.unison = 0;
        render_n(&mut l, 2000);
        l
    });
    moved.note_on(48, 100);
    let (a, b) = (held.render_frame(), moved.render_frame());
    assert_eq!(moved.voices[0].sample_zone_idx, Some(0));
    assert!(
        (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4,
        "{a:?} {b:?}"
    );
}

/// The firmware pitch alone (the default) keeps the copies: the neighbour zones are opt-in.
#[test]
fn the_firmware_pitch_without_the_unison_switch_plays_no_plan() {
    let mut s = layer(sound([70; 3], true), 3, true);
    s.sample_unison_fw = false;
    s.note_on(60, 100);
    assert!(s.voices[0].sample_unison.is_none());
}
