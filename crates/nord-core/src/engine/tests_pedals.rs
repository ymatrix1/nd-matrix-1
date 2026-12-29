//! Engine pedal, swell, pitch-stick and SUSTPED routing tests.

use super::pedals::*;
use super::*;
use crate::organ::OrganModel;

fn cc_global(e: &mut Stage4Engine, controller: u8, value: u8) {
    e.handle_midi(MidiEvent::ControlChange {
        channel: 0,
        controller,
        value,
    });
}

fn peak(frames: impl Iterator<Item = [f32; 2]>) -> f32 {
    frames.fold(0.0f32, |m, f| m.max(f[0].abs()).max(f[1].abs()))
}

#[test]
fn swell_cc4_scales_the_organ_output() {
    let render = |swell: u8, model: OrganModel| {
        let mut e = Stage4Engine::new(48_000.0);
        e.scene.scene_1_mask = 1 << LayerId::OrganA as u8;
        e.organ_a.model = model;
        e.organ_a.drawbars = [0, 0, 8, 8, 0, 0, 0, 0, 0];
        cc_global(&mut e, cc::ORGAN_SWELL, swell);
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        peak((0..8192).map(|_| e.render_frame()).skip(2048))
    };
    let full = render(127, OrganModel::B3);
    let low = render(0, OrganModel::B3);
    assert!(full > 1e-4, "organ is silent");
    assert!(low > 0.0 && low < 0.5 * full, "B3 floor {low} vs {full}");
    let f = render(0, OrganModel::Farfisa);
    assert!(f < 1e-6, "{f}");
}

#[test]
fn swell_scales_the_organ_frames_exactly() {
    let mut e = Stage4Engine::new(48_000.0);
    e.pedals.swell = 0.0;
    let (mut a, mut b) = ([1.0f32, -1.0], [0.5f32, -0.5]);
    super::pedals::apply_organ_swell([&mut a, &mut b], e.organ_swell_gains());
    assert_eq!(a, [B3_SWELL_FLOOR, -B3_SWELL_FLOOR]);
    assert_eq!(b, [0.5 * B3_SWELL_FLOOR, -0.5 * B3_SWELL_FLOOR]);
}

#[test]
fn swell_function_volume_and_wheel_morph_and_ctrl_swell() {
    let mut e = Stage4Engine::new(48_000.0);
    e.pedals.swell_func = SwellFunc::Volume;
    cc_global(&mut e, cc::ORGAN_SWELL, 0);
    assert_eq!(e.pedals.volume_gain(), 0.0);
    assert_eq!(e.pedals.organ_swell_gain(OrganModel::B3), 1.0);
    e.pedals.swell_func = SwellFunc::WheelMorph;
    cc_global(&mut e, cc::ORGAN_SWELL, 127);
    assert_eq!(e.morph_controllers.mod_wheel, 1.0);
    e.pedals.control_func = ControlFunc::CtrlSwell;
    cc_global(&mut e, cc::CONTROL_PEDAL, 0);
    assert_eq!(e.pedals.swell, 0.0);
    assert_eq!(e.morph_controllers.control_pedal, 0.0);
    e.pedals.control_gain = 2.0;
    cc_global(&mut e, cc::CONTROL_PEDAL, 40);
    assert!((e.morph_controllers.control_pedal - 40.0 / 127.0 * 65.0 / 64.0).abs() < 1e-6);
    e.pedals.legacy_gain = true;
    cc_global(&mut e, cc::CONTROL_PEDAL, 40);
    assert!((e.morph_controllers.control_pedal - 80.0 / 127.0).abs() < 1e-6);
}

#[test]
fn sustain_defers_synth_release_only_with_sustped() {
    let mut e = Stage4Engine::new(48_000.0);
    let idx = LayerId::SynthA as usize;
    assert!(e.pedals.sustped[idx], "on in a new engine (D1314)");
    e.pedals.sustped[idx] = false;
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
        velocity: 0,
    });
    assert_eq!(
        e.pedals.held[idx], 0,
        "SUSTPED off: key release is immediate"
    );
    e.pedals.sustped[idx] = true;
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 62,
        velocity: 100,
    });
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note: 62,
        velocity: 0,
    });
    e.refresh_pedal_routing();
    assert_eq!(e.pedals.held[idx], 1u128 << 62);
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 0);
    assert_eq!(e.pedals.held[idx], 0, "pedal up releases the held key");
}

#[test]
fn restriking_a_held_note_cancels_its_deferred_release() {
    let mut e = Stage4Engine::new(48_000.0);
    let idx = LayerId::OrganA as usize;
    e.pedals.sustped[idx] = true;
    e.refresh_pedal_routing();
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
    for on in [true, false, true] {
        let ev = if on {
            MidiEvent::NoteOn {
                channel: 0,
                note: 64,
                velocity: 90,
            }
        } else {
            MidiEvent::NoteOff {
                channel: 0,
                note: 64,
                velocity: 0,
            }
        };
        e.handle_midi(ev);
    }
    assert_eq!(e.pedals.held[idx], 0);
}

/// Firmware (ARM run, `synth-sustped.md` s5): pedal up with the re-struck key still down sends no
/// key-off for either voice; both get theirs when that key is released.
#[test]
fn a_restruck_note_keeps_both_voices_until_the_second_key_is_released() {
    let mut e = Stage4Engine::new(48_000.0);
    let idx = LayerId::SynthA as usize;
    e.synth_a.firmware_restrike = true;
    e.pedals.sustped[idx] = true;
    e.refresh_pedal_routing();
    let key = |e: &mut Stage4Engine, down: bool| {
        e.handle_midi(if down {
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            }
        } else {
            MidiEvent::NoteOff {
                channel: 0,
                note: 60,
                velocity: 0,
            }
        });
    };
    let gated = |e: &Stage4Engine| e.synth_a.gated_voices();
    key(&mut e, true);
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
    key(&mut e, false);
    key(&mut e, true);
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 0);
    assert_eq!(
        gated(&e),
        2,
        "pedal up with the second key down releases nothing"
    );
    key(&mut e, false);
    assert_eq!(gated(&e), 0, "the second key-up releases both");
}

/// Arpeggiator steps are not key strikes: the switch leaves them on the voice of their note.
#[test]
fn the_restrike_switch_leaves_arpeggiator_steps_on_their_voice() {
    let voices = |restrike: bool| {
        let mut e = Stage4Engine::new(48_000.0);
        e.synth_a.firmware_restrike = restrike;
        e.synth_a.arp_mode = crate::synth::ArpMode::Up;
        e.synth_a.note_on(60, 100);
        let mut most = 0;
        for _ in 0..96_000 {
            e.synth_a.render_frame();
            most = most.max(e.synth_a.active_voices().count());
        }
        most
    };
    assert_eq!(voices(true), voices(false));
}

#[test]
fn half_pedal_band_slows_piano_release() {
    // the continuous depth reading of the legacy path (`--legacy-pedal-cc64`)
    let mut e = Stage4Engine::new(48_000.0);
    e.firmware_cc64 = false;
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 40);
    assert!(e.piano_a.damper_half && !e.piano_a.damper_pedal_down);
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 10);
    assert!(!e.piano_a.damper_half, "below the band the dampers rest");
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
    assert!(e.piano_a.damper_pedal_down && !e.piano_a.damper_half);
}

#[test]
fn pstick_defaults_follow_the_firmware() {
    let mut e = Stage4Engine::new(48_000.0);
    let csv = include_str!("../../../../docs/research/arm-edit-params.csv");
    let default = |name: &str| {
        let row = csv
            .lines()
            .map(|l| l.split(',').collect::<Vec<_>>())
            .find(|c| c.len() > 6 && c[3] == name)
            .unwrap_or_else(|| panic!("{name}"));
        row[6] == "1"
    };
    let (organ, piano, synth) = (
        default("Edt_OrgCom_kOrgPStickEnable"),
        default("Edt_Pno_kPStickEnable"),
        default("Edt_Syn_kPStickEnable"),
    );
    assert_eq!(
        e.pedals.pstick,
        [organ, organ, piano, piano, synth, synth, synth]
    );
    assert_eq!(
        e.pedals.pstick,
        [false, false, false, false, true, true, true]
    );
    e.handle_midi(MidiEvent::PitchBend {
        channel: 0,
        value: 16383,
    });
    assert!(
        (e.synth_a.bend_cents - 200.0).abs() < 0.1,
        "stick bends a fresh synth"
    );
    assert_eq!(e.organ_a.bend_cents(), 0.0);
    assert_eq!(e.piano_a.bend_cents(), 0.0);
}

#[test]
fn pitch_stick_bends_synth_by_range_and_aux_always() {
    let mut e = Stage4Engine::new(48_000.0);
    let bend = |e: &mut Stage4Engine, ch: u8, v: u16| {
        e.handle_midi(MidiEvent::PitchBend {
            channel: ch,
            value: v,
        })
    };
    e.pedals.pstick[LayerId::SynthA as usize] = false;
    bend(&mut e, 0, 16383);
    assert_eq!(e.synth_a.bend_cents, 0.0, "PSTICK off");
    e.pedals.pstick[LayerId::SynthA as usize] = true;
    e.refresh_pedal_routing();
    assert!((e.synth_a.bend_cents - 200.0).abs() < 0.1);
    e.pedals.pstick_range[LayerId::SynthA as usize] = 12i8;
    bend(&mut e, 0, 0);
    assert!((e.synth_a.bend_cents + 1200.0).abs() < 1e-3);
    bend(&mut e, 0, 8192);
    assert_eq!(e.synth_a.bend_cents, 0.0);
    e.aux_kb.enabled = true;
    e.aux_kb.layers[LayerId::SynthB as usize] = true;
    bend(&mut e, 15, 16383);
    assert!(e.synth_b.bend_cents > 190.0, "aux layer follows aux bend");
    assert_eq!(e.synth_c.bend_cents, 0.0);
}

#[test]
fn pitch_bend_changes_the_rendered_synth_signal() {
    let run = |bend: bool| {
        let mut e = Stage4Engine::new(48_000.0);
        e.pedals.pstick[LayerId::SynthA as usize] = true;
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        if bend {
            e.handle_midi(MidiEvent::PitchBend {
                channel: 0,
                value: 16383,
            });
        }
        (0..4096).map(|_| e.render_frame()).collect::<Vec<_>>()
    };
    let (flat, bent) = (run(false), run(true));
    assert!(flat.iter().any(|f| f[0].abs() > 1e-4));
    assert!(flat != bent);
    assert!(bent.iter().all(|f| f[0].is_finite()));
}

#[test]
fn aux_sustain_holds_aux_layers_without_sustped() {
    let mut e = Stage4Engine::new(48_000.0);
    e.aux_kb.enabled = true;
    e.aux_kb.layers[LayerId::OrganB as usize] = true;
    e.scene.scene_1_mask |= 1 << LayerId::OrganB as u8;
    e.handle_midi(MidiEvent::ControlChange {
        channel: 15,
        controller: cc::SUSTAIN_PEDAL,
        value: 127,
    });
    e.handle_midi(MidiEvent::NoteOn {
        channel: 15,
        note: 55,
        velocity: 90,
    });
    e.handle_midi(MidiEvent::NoteOff {
        channel: 15,
        note: 55,
        velocity: 0,
    });
    assert_eq!(e.pedals.held[LayerId::OrganB as usize], 1u128 << 55);
}

#[test]
fn rotor_pedal_and_foot_switch_functions() {
    let mut e = Stage4Engine::new(48_000.0);
    e.organ_a.rotary_speed = RotarySpeed::Slow;
    e.rotor_pedal(true);
    e.rotor_pedal(false);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Fast, "toggle latches");
    e.rotor_pedal(true);
    assert_eq!(e.organ_b.rotary_speed, RotarySpeed::Slow);
    e.rotor_pedal(false);
    e.pedals.rotor_func = RotorFunc::Hold;
    e.rotor_pedal(true);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Fast);
    e.rotor_pedal(false);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Slow);
    e.pedals.foot_switch = FootSwitchFunc::LayerSceneToggle;
    e.foot_switch(true);
    e.foot_switch(false);
    assert!(e.scene.scene_2_active);
    e.pedals.foot_switch = FootSwitchFunc::LayerSceneHold;
    e.foot_switch(true);
    e.foot_switch(false);
    assert!(!e.scene.scene_2_active);
    e.pedals.right_pedal = RightPedal::SusRotorToggle;
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
    assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Fast);
}

/// Piano A state after CC64 messages: `(damper down, half)`.
fn damper(e: &Stage4Engine) -> (bool, bool) {
    (e.piano_a.damper_pedal_down, e.piano_a.damper_half)
}

#[test]
fn cc64_acts_only_on_the_exact_firmware_values_from_up() {
    // ARM run, tools/arm_pedal_probe.py --preset sustain-law:N (docs/research/pedals-firmware.md s3)
    for n in [1u8, 40, 63, 65, 100, 126] {
        let mut e = Stage4Engine::new(48_000.0);
        cc_global(&mut e, cc::SUSTAIN_PEDAL, n);
        assert_eq!(damper(&e), (false, false), "CC64 = {n} from up is ignored");
    }
    let mut e = Stage4Engine::new(48_000.0);
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 64);
    assert_eq!(
        damper(&e),
        (false, true),
        "64 is the half position, not down"
    );
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
    assert_eq!(damper(&e), (true, false), "127 is the full pedal");
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 0);
    assert_eq!(damper(&e), (false, false), "0 is up");
}

#[test]
fn cc64_other_values_leave_the_full_and_half_pedal_as_they_are() {
    for n in [1u8, 40, 63, 65, 100, 126] {
        let mut e = Stage4Engine::new(48_000.0);
        cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
        cc_global(&mut e, cc::SUSTAIN_PEDAL, n);
        assert_eq!(damper(&e), (true, false), "CC64 = {n} from full is ignored");
        cc_global(&mut e, cc::SUSTAIN_PEDAL, 64);
        assert_eq!(
            damper(&e),
            (false, true),
            "64 leaves the full pedal for half"
        );
        cc_global(&mut e, cc::SUSTAIN_PEDAL, n);
        assert_eq!(damper(&e), (false, true), "CC64 = {n} from half is ignored");
    }
}

#[test]
fn cc64_continuous_depth_returns_with_the_legacy_flag() {
    let mut e = Stage4Engine::new(48_000.0);
    e.firmware_cc64 = false;
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 100);
    assert_eq!(damper(&e), (true, false), "legacy: 100 is down");
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 0);
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 64);
    assert_eq!(damper(&e), (true, false), "legacy: 64 is down");
}

#[test]
fn cc64_half_holds_no_synth_note_and_the_aux_channel_follows_the_same_law() {
    // half is a slow release of the pianos; by default a synth layer with SUSTPED releases (the
    // firmware holds, opt-in `firmware_sustain_hold`, `sustain_hold.rs`)
    let mut e = Stage4Engine::new(48_000.0);
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 64);
    assert_eq!(e.pedals.sustain[PedalSource::Global as usize], 0);
    e.set_sustain_cc(PedalSource::Aux, 100);
    assert_eq!(
        e.pedals.sustain[PedalSource::Aux as usize],
        0,
        "Aux 100 ignored"
    );
    e.set_sustain_cc(PedalSource::Aux, 127);
    assert_eq!(e.pedals.sustain[PedalSource::Aux as usize], 127);
}

/// An engine with one synth A key released under a held pedal, so its release is deferred.
fn with_a_deferred_synth_note() -> (Stage4Engine, usize) {
    let mut e = Stage4Engine::new(48_000.0);
    let idx = LayerId::SynthA as usize;
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 127);
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 62,
        velocity: 100,
    });
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note: 62,
        velocity: 0,
    });
    assert_eq!(e.pedals.held[idx], 1u128 << 62);
    (e, idx)
}

#[test]
fn a_program_with_sustped_off_releases_the_deferred_note() {
    let (mut e, idx) = with_a_deferred_synth_note();
    let mut prog = crate::cbin::ProgramDecoded::default();
    prog.synth.layer_a.enabled = true;
    prog.global.synth_sustain = [false; 3];
    e.apply_program(&prog);
    assert!(!e.pedals.sustped[idx]);
    assert_eq!(e.pedals.held[idx], 0);
}

#[test]
fn the_sustain_opt_out_releases_the_deferred_note() {
    for exact in [false, true] {
        let (mut e, idx) = with_a_deferred_synth_note();
        let off = crate::render_opts::FirmwareOptions {
            synth_sustain_pedal: false,
            ..crate::render_opts::FirmwareOptions::default()
        };
        if exact {
            off.apply_exact(&mut e);
        } else {
            off.apply_to(&mut e);
        }
        assert_eq!(e.pedals.held[idx], 0, "exact = {exact}");
    }
}

#[test]
fn a_program_load_keeps_the_note_the_half_pedal_holds() {
    let mut e = Stage4Engine::new(48_000.0);
    e.firmware_cc64 = true;
    e.firmware_sustain_hold = true;
    let idx = LayerId::SynthA as usize;
    cc_global(&mut e, cc::SUSTAIN_PEDAL, 64);
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 62,
        velocity: 100,
    });
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note: 62,
        velocity: 0,
    });
    assert_eq!(e.pedals.held[idx], 1u128 << 62);
    let mut prog = crate::cbin::ProgramDecoded::default();
    prog.synth.layer_a.enabled = true;
    prog.global.synth_sustain = [true; 3];
    e.apply_program(&prog);
    assert_eq!(e.pedals.held[idx], 1u128 << 62);
}

#[test]
fn a_program_with_sustped_off_releases_the_sostenuto_note() {
    let mut e = Stage4Engine::new(48_000.0);
    e.firmware_sustain_hold = true;
    let idx = LayerId::SynthA as usize;
    e.handle_midi(MidiEvent::NoteOn {
        channel: 0,
        note: 62,
        velocity: 100,
    });
    cc_global(&mut e, cc::SOSTENUTO_PEDAL, 127);
    e.handle_midi(MidiEvent::NoteOff {
        channel: 0,
        note: 62,
        velocity: 0,
    });
    assert_eq!(e.pedals.held[idx], 1u128 << 62);
    let mut prog = crate::cbin::ProgramDecoded::default();
    prog.synth.layer_a.enabled = true;
    prog.global.synth_sustain = [false; 3];
    e.apply_program(&prog);
    assert_eq!(e.pedals.held[idx], 0);
}

#[test]
fn right_pedal_rotor_functions_drive_the_rotary_with_sustain() {
    let run = |func| {
        let mut e = Stage4Engine::new(48_000.0);
        e.organ_a.rotary_speed = RotarySpeed::Slow;
        e.pedals.right_pedal = func;
        [127, 0, 127, 0].map(|value| {
            cc_global(&mut e, cc::SUSTAIN_PEDAL, value);
            e.organ_a.rotary_speed == RotarySpeed::Fast
        })
    };
    assert_eq!(run(RightPedal::Sustain), [false; 4]);
    assert_eq!(run(RightPedal::SusRotorHold), [true, false, true, false]);
    assert_eq!(run(RightPedal::SusRotorToggle), [true, true, false, false]);
}
