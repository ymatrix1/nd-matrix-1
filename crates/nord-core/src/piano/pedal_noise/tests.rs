use super::*;
use crate::engine::{PedalSource, Stage4Engine, StateMask};
use crate::midi::MidiEvent;
use crate::piano::PianoLayer;

const FS: f32 = 48_000.0;

/// The model all voicings share, as the classic voicing plays it.
fn classic(seed: u32) -> PedalNoise {
    let mut m = PedalNoise::new(FS, seed);
    m.set_voicing(Voicing::Classic);
    m
}

fn render(model: &mut PedalNoise, frames: usize) -> Vec<[f32; 3]> {
    (0..frames).map(|_| model.next_frame()).collect()
}

fn energy(x: &[[f32; 3]]) -> f32 {
    x.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum()
}

#[test]
fn a_press_is_stereo_bounded_and_dies_away() {
    let mut m = classic(11);
    m.observe_damper(127);
    m.damper(true);
    let out = render(&mut m, 48_000);
    assert!(out.iter().flatten().all(|x| x.is_finite() && x.abs() < 0.5));
    assert!(energy(&out[..9600]) > 1e-4);
    assert!(out.iter().any(|f| (f[0] - f[1]).abs() > 1e-4));
    assert!(out.iter().any(|f| f[2].abs() > 1e-5));
    render(&mut m, 48_000 * 5);
    assert_eq!(energy(&render(&mut m, 4800)), 0.0);
}

#[test]
fn same_seed_same_audio_and_each_press_varies() {
    let press = |m: &mut PedalNoise| {
        m.damper(true);
        let a = render(m, 24_000);
        m.damper(false);
        render(m, 48_000 * 5);
        a
    };
    let (mut a, mut b) = (PedalNoise::new(FS, 4), PedalNoise::new(FS, 4));
    let first = press(&mut a);
    assert_eq!(first, press(&mut b));
    assert_ne!(first, press(&mut a));
}

#[test]
fn releasing_the_pedal_ends_the_rumble() {
    let rumble_after = |release: bool| {
        let mut m = classic(2);
        m.damper(true);
        render(&mut m, 48_000);
        if release {
            m.damper(false);
        }
        render(&mut m, 14_400);
        m.rumble
    };
    assert!(rumble_after(false) > 0.0);
    assert!(rumble_after(true) < 0.05 * rumble_after(false));
}

#[test]
fn the_layer_plays_the_model_in_stereo() {
    let run = || {
        let mut p = PianoLayer::new(FS);
        p.set_damper_pedal(true, 127);
        let mut out: Vec<[f32; 2]> = (0..9600).map(|_| p.render_frame()).collect();
        p.set_soft_pedal(true, 127);
        p.set_sostenuto_pedal(true, 127);
        p.set_damper_pedal(false, 0);
        out.extend((0..9600).map(|_| p.render_frame()));
        out
    };
    let out = run();
    assert!(out.iter().any(|f| f[0] != f[1]));
    assert_eq!(out, run());
}

#[test]
fn pedal_noise_off_is_silent() {
    let mut p = PianoLayer::new(FS);
    p.pedal_noise_enabled = false;
    p.string_resonance_enabled = false;
    p.set_damper_pedal(true, 127);
    assert!((0..4800).all(|_| p.render_frame() == [0.0, 0.0]));
}

/// The default CC64 law drops intermediate values; the speed must still see them.
#[test]
fn a_slow_midi_ramp_reaches_the_speed_through_the_engine() {
    let rumble = |ramp: &[u8]| {
        let mut e = Box::new(Stage4Engine::new(FS));
        assert!(e.firmware_cc64);
        e.piano_a.set_classic_pedal_noise(true);
        for &value in ramp {
            cc64(&mut e, value);
            (0..2400).for_each(|_| {
                e.piano_a.render_frame();
            });
        }
        cc64(&mut e, 127);
        assert!(e.piano_a.damper_pedal_down);
        e.piano_a.pedal_model.rumble
    };
    let fast = rumble(&[]);
    let slow = rumble(&[10, 25, 40, 55, 64, 70, 85, 100]);
    assert!(slow < 0.7 * fast, "slow {slow} fast {fast}");
}

fn cc64(e: &mut Stage4Engine, value: u8) {
    e.handle_midi(MidiEvent::ControlChange {
        channel: 0,
        controller: crate::midi::cc::SUSTAIN_PEDAL,
        value,
    });
}

#[test]
fn soft_and_sostenuto_reach_their_own_events() {
    let mut p = PianoLayer::new(FS);
    p.set_soft_pedal(true, 127);
    assert!(p.pedal_model.events[Kind::SoftShift as usize].active());
    assert!(!p.pedal_model.events[Kind::Sostenuto as usize].active());
    p.set_sostenuto_pedal(true, 127);
    assert!(p.pedal_model.events[Kind::Sostenuto as usize].active());
    assert!(!p.pedal_model.events[Kind::DamperDown as usize].active());
}

#[test]
fn the_two_engine_layers_do_not_share_noise() {
    let mut e = Box::new(Stage4Engine::new(FS));
    for p in [&mut e.piano_a, &mut e.piano_b] {
        p.pedal_model.damper(true);
    }
    let a = render(&mut e.piano_a.pedal_model, 4800);
    assert_ne!(a, render(&mut e.piano_b.pedal_model, 4800));
    // Layer Init and recall keep each layer's own seed.
    let mut fresh = PianoLayer::new(FS);
    fresh.keep_run_switches(&e.piano_b);
    assert_eq!(fresh.pedal_model.seed(), SECOND_LAYER_SEED);
}

#[test]
fn the_level_does_not_follow_the_sample_rate() {
    let rms = |fs: f32| {
        let mut m = PedalNoise::new(fs, 9);
        m.damper(true);
        let n = (0.5 * fs) as usize;
        10.0 * (energy(&render(&mut m, n)) / n as f32).log10()
    };
    let reference = rms(48_000.0);
    for fs in [22_050.0, 96_000.0, 192_000.0] {
        let diff = rms(fs) - reference;
        assert!(diff.abs() < 1.5, "{fs} Hz: {diff} dB");
    }
}

#[test]
fn panic_and_switching_the_noise_off_end_the_rumble() {
    let mut e = Box::new(Stage4Engine::new(FS));
    e.piano_a.string_resonance_enabled = false;
    cc64(&mut e, 127);
    (0..4800).for_each(|_| {
        e.piano_a.render_frame();
    });
    e.panic();
    assert!((0..4800).all(|_| e.piano_a.render_frame() == [0.0, 0.0]));

    let mut p = PianoLayer::new(FS);
    p.string_resonance_enabled = false;
    p.set_damper_pedal(true, 127);
    (0..4800).for_each(|_| {
        p.render_frame();
    });
    p.pedal_noise_enabled = false;
    assert!((0..4800).all(|_| p.render_frame() == [0.0, 0.0]));
}

#[test]
fn a_pedal_the_layer_does_not_use_leaves_its_speed_alone() {
    let mut e = Box::new(Stage4Engine::new(FS));
    // The rumble level, which shows the speed, is the classic model's.
    e.piano_a.set_classic_pedal_noise(true);
    for value in [10, 25, 40, 55, 70, 85, 100] {
        cc64(&mut e, value);
        // Aux KB is off, so its release reaches no layer.
        e.set_sustain_cc(PedalSource::Aux, 0);
        (0..2400).for_each(|_| {
            e.piano_a.render_frame();
        });
    }
    cc64(&mut e, 127);
    assert!(e.piano_a.pedal_model.rumble < 0.7 * RUMBLE_LEVEL);
}

#[test]
fn a_recalled_layer_does_not_replay_the_old_rumble() {
    let mut e = Box::new(Stage4Engine::new(FS));
    cc64(&mut e, 127);
    (0..4800).for_each(|_| {
        e.piano_a.render_frame();
    });
    assert!(e.piano_a.pedal_model.sounding(), "something to silence");
    let quiet =
        |m: &PedalNoise| m.rumble == 0.0 && !m.events.iter().any(|ev| ev.active()) && !m.sounding();
    let state = e.capture_state();
    let mut swapped = e.capture_state();
    cc64(&mut e, 0);
    e.apply_state(state);
    assert!(quiet(&e.piano_a.pedal_model));
    // Undo, paste and the standalone recall go through the swap instead.
    cc64(&mut e, 0);
    cc64(&mut e, 127);
    e.swap_state(&mut swapped, StateMask::ALL);
    assert!(quiet(&e.piano_a.pedal_model));
}

/// Level in dB of `len` frames from `from` after a pedal movement of `voicing`.
fn level(voicing: Voicing, down: bool, from: usize, len: usize) -> f32 {
    let mut m = PedalNoise::new(FS, 9);
    m.set_voicing(voicing);
    if !down {
        m.damper(true);
        m.silence();
    }
    m.damper(down);
    let out = render(&mut m, from + len);
    10.0 * (energy(&out[from..]) / len as f32 + 1e-20).log10()
}

#[test]
fn the_salamander_voicing_has_the_recorded_balance() {
    for down in [true, false] {
        let drop =
            level(Voicing::Classic, down, 0, 14_400) - level(Voicing::Salamander, down, 0, 14_400);
        assert!(drop > 10.0, "down {down}: {drop} dB quieter");
    }
    // Pedal down keeps ringing: the recordings lose only a few dB in the first two seconds.
    let fall = |v| level(v, true, 4800, 4800) - level(v, true, 96_000, 4800);
    assert!(fall(Voicing::Salamander) < 15.0);
    assert!(fall(Voicing::Classic) > 30.0);
}

#[test]
fn changing_the_voicing_stops_the_sound_and_keeps_the_seed() {
    let mut m = PedalNoise::new(FS, 6);
    m.damper(true);
    render(&mut m, 4800);
    m.set_voicing(Voicing::Salamander);
    assert!(!m.sounding());
    assert_eq!((m.seed(), m.voicing()), (6, Voicing::Salamander));
}

#[test]
fn the_video_voicing_takes_the_damper_and_switches_off_cleanly() {
    let press = |m: &mut PedalNoise| {
        m.observe_damper(127);
        m.damper(true);
        render(m, 48_000)
    };
    let mut m = PedalNoise::new(FS, 11);
    assert_eq!(m.voicing(), Voicing::Video, "the default");
    let video = press(&mut m);
    let mut classic = PedalNoise::new(FS, 11);
    classic.switch_voicing(Voicing::Classic, true);
    let plain = press(&mut classic);
    // The thud still rings after a second; the classic knock is long over.
    assert!(energy(&video[36_000..]) > 100.0 * energy(&plain[36_000..]));
    assert!(video.iter().all(|f| f[2] == 0.0), "no send to the strings");
    // Turning another voicing off leaves this one; turning this one off restores the default.
    classic.switch_voicing(Voicing::Salamander, false);
    assert_eq!(classic.voicing(), Voicing::Classic);
    classic.switch_voicing(Voicing::Classic, false);
    assert_eq!(classic.voicing(), Voicing::Video);
    assert!(!classic.sounding());
    classic.observe_damper(0);
    let mut fresh = PedalNoise::new(FS, 11);
    assert_eq!(press(&mut fresh), video);
}

#[test]
fn a_cc_ramp_through_the_engine_is_a_foot_and_a_jump_is_the_thud() {
    let run = |ramp: bool| {
        let mut e = Stage4Engine::new(FS);
        if ramp {
            for value in [15u8, 30, 50, 70, 90, 110] {
                e.set_sustain_cc(PedalSource::Global, value);
                for _ in 0..1440 {
                    e.piano_a.render_frame();
                }
            }
        }
        e.set_sustain_cc(PedalSource::Global, 127);
        (0..9600)
            .flat_map(|_| e.piano_a.render_frame())
            .fold(0.0f32, |m, y| m.max(y.abs()))
    };
    assert!(run(false) > 10.0 * run(true));
}

#[test]
fn a_reseeded_model_is_a_new_one() {
    let mut used = PedalNoise::new(FS, 11);
    used.set_voicing(Voicing::Video);
    used.observe_damper(127);
    used.damper(true);
    render(&mut used, 4800);
    used.reseed(SECOND_LAYER_SEED);
    let fresh = PedalNoise::new(FS, SECOND_LAYER_SEED);
    assert_eq!(format!("{used:?}"), format!("{fresh:?}"));
}

#[test]
fn a_reseeded_model_keeps_its_voicing() {
    for voicing in [Voicing::Classic, Voicing::Salamander] {
        let mut used = PedalNoise::new(FS, 11);
        used.set_voicing(voicing);
        used.reseed(SECOND_LAYER_SEED);
        let mut fresh = PedalNoise::new(FS, SECOND_LAYER_SEED);
        fresh.set_voicing(voicing);
        assert_eq!(format!("{used:?}"), format!("{fresh:?}"));
    }
}

/// The opt-out is the noise the program played before D1763: the energy of each quarter second of
/// a press and a release (left, right, send), recorded from `main` before the change.
#[test]
fn the_classic_voicing_is_the_previous_pedal_noise() {
    /// EMPIRICAL: our own render, not hardware: this press and release run on `main` before D1763.
    const MAIN: [[f64; 3]; 4] = [
        [
            5.167981163419577e-1,
            4.2747647739913497e-1,
            7.87854866321907e-3,
        ],
        [
            2.295815262668422e-3,
            1.6798928216276087e-3,
            3.740389740510756e-5,
        ],
        [
            2.181236717732464e-1,
            1.875120518379778e-1,
            9.963441281869578e-8,
        ],
        [
            2.9585176875930933e-4,
            2.1644302842973036e-4,
            1.7538737952963231e-10,
        ],
    ];
    let mut m = classic(11);
    m.observe_damper(127);
    m.damper(true);
    let mut out = render(&mut m, 24_000);
    m.observe_damper(0);
    m.damper(false);
    out.extend(render(&mut m, 24_000));
    for (part, want) in out.chunks(12_000).zip(MAIN) {
        for (channel, want) in want.into_iter().enumerate() {
            let got: f64 = part.iter().map(|f| f64::from(f[channel]).powi(2)).sum();
            // Platform maths libraries differ in the last bits.
            assert!((got / want - 1.0).abs() < 1e-3, "{channel}: {got} {want}");
        }
    }
}

/// A program without the piano layer makes no pedal thud, as no piano is there to make it.
#[test]
fn a_piano_layer_outside_the_scene_plays_no_video_noise() {
    let level = |scene: u8| {
        let mut e = Stage4Engine::new(FS);
        e.scene.scene_1_mask = scene;
        e.set_sustain_cc(PedalSource::Global, 127);
        e.set_sustain_cc(PedalSource::Global, 0);
        (0..4800)
            .flat_map(|_| e.piano_a.render_frame())
            .fold(0.0f32, |m, y| m.max(y.abs()))
    };
    assert!(level(1 << crate::morph::LayerId::PianoA as u8) > 0.01);
    assert_eq!(level(1 << crate::morph::LayerId::OrganA as u8), 0.0);
}

/// The video sounds set their own noise level at the running rate: the model adds no scaling.
#[test]
fn the_video_sounds_are_not_rescaled_with_the_sample_rate() {
    let mut model = PedalNoise::new(96_000.0, 11);
    let mut alone = model.clone_video_for_test();
    model.observe_damper(127);
    model.damper(true);
    alone.press(0.0);
    for _ in 0..4800 {
        let [l, r, _] = model.next_frame();
        assert_eq!([l, r], alone.next_frame());
    }
}
