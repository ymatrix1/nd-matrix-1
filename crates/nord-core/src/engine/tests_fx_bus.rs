//! The engine side of `FirmwareFx::delay_bus_scale` (`fx/fw_delay_bus.rs`): the gain the firmware
//! has in front of its delay runs inside the rack, ahead of the delay, and the mix skips it.

use super::*;
use crate::piano::npno_level::{test_image, NpnoLevel};
use crate::piano::NpnoSound;

const FS: f32 = 48_000.0;

/// One held organ note through delay and reverb on organ layer A.
fn organ(scaled: bool) -> Stage4Engine {
    let mut e = Stage4Engine::new(FS);
    e.scene.scene_1_mask = 1 << LayerId::OrganA as u8;
    let c = &mut e.fx_chains[0];
    c.firmware_fx.delay_bus_scale = scaled;
    c.delay_enabled = true;
    c.delay_feedback = 0.8;
    c.delay_mix = 0.5;
    c.delay_time_ms = 60.0;
    c.snap_delay_time(120.0);
    c.reverb_mix = 0.5;
    c.bypass_reverb = false;
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    e
}

fn peak(e: &mut Stage4Engine, frames: usize) -> f32 {
    (0..frames)
        .map(|_| e.render_frame_multi()[0].abs())
        .fold(0.0, f32::max)
}

fn release(e: &mut Stage4Engine) {
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
        velocity: 0,
    });
}

#[test]
fn moving_the_organ_fader_under_ringing_echoes_does_not_amplify_them() {
    for low in [10.0 / 127.0, 0.0] {
        let run = |move_fader: bool| {
            let mut e = organ(true);
            peak(&mut e, 12_000);
            release(&mut e);
            peak(&mut e, 2_000);
            if move_fader {
                e.layer_levels[0] = MorphParameter::new(low);
            }
            let down = peak(&mut e, 12_000);
            e.layer_levels[0] = MorphParameter::new(1.0);
            (down, peak(&mut e, 24_000))
        };
        let (still, moved) = (run(false), run(true));
        assert!(still.0 > 1e-4, "the echoes ring: {still:?}");
        // the line and the reverb hold faded samples, so a later move cannot raise them
        assert!(moved.0 <= still.0 * 1.05, "down {low}: {moved:?} {still:?}");
        assert!(moved.1 <= still.1 * 1.05, "up {low}: {moved:?} {still:?}");
    }
}

#[test]
fn a_still_organ_fader_is_applied_once() {
    let render = |scaled: bool, bypass: bool| {
        let mut e = organ(scaled);
        e.layer_levels[0] = MorphParameter::new(0.5);
        e.fx_chains[0].bypass = bypass;
        (0..8_000)
            .map(|_| e.render_frame_multi()[0])
            .collect::<Vec<_>>()
    };
    for bypass in [false, true] {
        let (off, on) = (render(false, bypass), render(true, bypass));
        assert!(off.iter().any(|v| v.abs() > 1e-4));
        for (a, b) in off.iter().zip(&on) {
            assert!((a - b).abs() < 1e-5, "bypass {bypass}: {a} {b}");
        }
    }
}

#[test]
fn a_block_hands_each_rack_the_gain_the_firmware_has_before_its_delay() {
    let mut e = Stage4Engine::new(FS);
    let pcm: Vec<f32> = (0..1_000).map(|n| (n as f32 * 0.05).sin()).collect();
    let mut npno = NpnoSound::new_synthetic("t", 60, &pcm, 44_100.0);
    npno.firmware_level =
        NpnoLevel::parse(&test_image(60, &[(0, 66, 0)], 40)).map(std::sync::Arc::new);
    e.piano_b.set_sound(Some(std::sync::Arc::new(npno)));
    e.piano_b.receiver_chain_scale = true;
    e.firmware_piano_fx1 = true;
    for (i, level) in e.layer_levels.iter_mut().enumerate() {
        *level = MorphParameter::new(if i == 1 { 0.25 } else { 0.5 });
    }
    e.render_frames(16, |_, _| {});
    let got: Vec<f32> = e.fx_chains.iter().map(|c| c.pre_delay_gain).collect();
    // organ A and B: their level law; piano B: the FX1 bus word; the rest: nothing
    assert_eq!(got[0], e.organ_a.level_law().layer_gain(0.5));
    assert_eq!(got[1], e.organ_b.level_law().layer_gain(0.25));
    assert_eq!(got[3], crate::level_chain::piano_fx1_bus_gain());
    assert_eq!([got[2], got[4], got[5], got[6]], [1.0; 4]);
}
