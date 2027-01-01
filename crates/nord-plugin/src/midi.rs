//! MIDI routing and event dispatching for the Nord Stage 4 plugin.
//!
//! Supports both:
//! - OmniSplit mode: Standard Nord Stage 4 hardware 4-zone keybed router & split crossfade.
//! - MultitimbralPerLayer mode: Dedicated MIDI channels for each layer:
//!   - Channel 0: Organ A
//!   - Channel 1: Organ B
//!   - Channel 2: Piano A
//!   - Channel 3: Piano B
//!   - Channel 4: Synth A
//!   - Channel 5: Synth B
//!   - Channel 6: Synth C

mod out;
pub use out::{send_midi_out, to_note_event};

use crate::params::{MidiRoutingMode, Stage4Params};
use nih_plug::prelude::*;
use nord_core::engine::Stage4Engine;
use nord_core::midi::{cc, MidiEvent as CoreMidiEvent};
use nord_core::morph::LayerId;
use nord_core::piano::PianoLayer;

/// Routes a plugin NoteEvent into the `Stage4Engine` based on `MidiRoutingMode`.
pub fn route_plugin_event(
    engine: &mut Stage4Engine,
    _params: &Stage4Params,
    mode: MidiRoutingMode,
    event: NoteEvent<()>,
) {
    // A wildcard key (CLAP `-1` arrives as 255) is not a MIDI note; the per-layer note tables
    // are indexed by `note`, so drop it here before the multitimbral path touches them.
    if let NoteEvent::NoteOn { note, .. }
    | NoteEvent::NoteOff { note, .. }
    | NoteEvent::Choke { note, .. } = event
    {
        if note >= 128 {
            return;
        }
    }
    match mode {
        MidiRoutingMode::OmniSplit => {
            // OmniSplit: translate NoteEvent into CoreMidiEvent and feed engine.handle_midi
            if let (Some(core_event), Some(source)) = (to_core_midi_event(&event), event.channel())
            {
                engine.handle_merged_midi(omni(engine, core_event), source);
            }
            if let NoteEvent::Choke { note, .. } = event {
                engine.piano_a.damp_top_key(note);
                engine.piano_b.damp_top_key(note);
            }
        }
        MidiRoutingMode::MultitimbralPerLayer => {
            // Multitimbral per layer: route notes directly to the specific layer
            match event {
                NoteEvent::NoteOn {
                    channel,
                    note,
                    velocity,
                    ..
                } => {
                    let vel = ((velocity * 127.0).round() as u8).clamp(1, 127);
                    match channel {
                        0 => engine.organ_a.note_on(note),
                        1 => engine.organ_b.note_on(note),
                        2 => engine.piano_a.note_on(note, vel),
                        3 => engine.piano_b.note_on(note, vel),
                        4 => engine.synth_a.note_on(note, vel),
                        5 => engine.synth_b.note_on(note, vel),
                        6 => engine.synth_c.note_on(note, vel),
                        _ => {
                            // Other channels fall back to omni split
                            if let Some(core_event) = to_core_midi_event(&event) {
                                engine.handle_midi(core_event);
                            }
                        }
                    }
                }
                NoteEvent::NoteOff { channel, note, .. } => match channel {
                    0 => engine.organ_a.note_off(note),
                    1 => engine.organ_b.note_off(note),
                    2 => engine.piano_a.note_off(note),
                    3 => engine.piano_b.note_off(note),
                    4 => engine.synth_a.note_off(note),
                    5 => engine.synth_b.note_off(note),
                    6 => engine.synth_c.note_off(note),
                    _ => {
                        // A wildcard channel (255) also releases the keys played directly.
                        if channel >= 16 {
                            for layer in LayerId::ALL {
                                release_direct(engine, layer, note);
                            }
                        }
                        if let Some(core_event) = to_core_midi_event(&event) {
                            engine.handle_midi(core_event);
                        }
                    }
                },
                NoteEvent::Choke { channel, note, .. } => match channel {
                    0 => engine.organ_a.note_off(note),
                    1 => engine.organ_b.note_off(note),
                    2 => choke_piano(&mut engine.piano_a, note),
                    3 => choke_piano(&mut engine.piano_b, note),
                    4 => engine.synth_a.note_off(note),
                    5 => engine.synth_b.note_off(note),
                    6 => engine.synth_c.note_off(note),
                    _ => {
                        for layer in LayerId::ALL {
                            match layer {
                                LayerId::PianoA => choke_piano(&mut engine.piano_a, note),
                                LayerId::PianoB => choke_piano(&mut engine.piano_b, note),
                                _ => release_direct(engine, layer, note),
                            }
                        }
                        // These channels reach the engine's held keys: release those too.
                        if let Some(core_event) = to_core_midi_event(&event) {
                            engine.handle_midi(core_event);
                        }
                    }
                },
                _ => {
                    // The notes above bypass the engine's held keys, so its All Notes Off
                    // and All Sound Off do not know them: release the channel's layer here.
                    if let NoteEvent::MidiCC {
                        channel,
                        cc: cc @ (cc::ALL_NOTES_OFF | cc::ALL_SOUND_OFF),
                        ..
                    } = event
                    {
                        release_layer(engine, channel, cc == cc::ALL_SOUND_OFF);
                    }
                    if let Some(core_event) = to_core_midi_event(&event) {
                        engine.handle_midi(core_event);
                    }
                }
            }
        }
    }
}

/// OmniSplit hears every channel: notes and performance controllers on a channel nothing listens
/// to are played as the Global channel. A layer or Aux KB channel keeps its own, and Program
/// Change and Bank Select stay on the Global channel only.
fn omni(engine: &Stage4Engine, mut event: CoreMidiEvent) -> CoreMidiEvent {
    let Some(global) = engine.global_midi_channel else {
        return event;
    };
    let channel = match &mut event {
        CoreMidiEvent::NoteOn { channel, .. }
        | CoreMidiEvent::NoteOff { channel, .. }
        | CoreMidiEvent::PitchBend { channel, .. }
        | CoreMidiEvent::ChannelAftertouch { channel, .. }
        | CoreMidiEvent::PolyAftertouch { channel, .. } => channel,
        CoreMidiEvent::ControlChange {
            channel,
            controller,
            ..
        } if !matches!(*controller, cc::BANK_SELECT_MSB | cc::BANK_SELECT_LSB) => channel,
        _ => return event,
    };
    let taken = engine.aux_kb.listens_on(*channel)
        || LayerId::ALL
            .iter()
            .any(|&layer| engine.route_for(layer, *channel).is_some());
    if !taken {
        *channel = global;
    }
    event
}

/// Note Off for every key of the layer that MIDI `channel` plays directly. A piano layer also
/// damps the notes ringing on keys without a damper (`sound_off`: even under a pedal).
fn release_layer(engine: &mut Stage4Engine, channel: u8, sound_off: bool) {
    match channel {
        2 => return engine.piano_a.release_all_keys(sound_off),
        3 => return engine.piano_b.release_all_keys(sound_off),
        _ => {}
    }
    for note in 0..128u8 {
        match channel {
            0 => engine.organ_a.note_off(note),
            1 => engine.organ_b.note_off(note),
            4 => engine.synth_a.note_off(note),
            5 => engine.synth_b.note_off(note),
            6 => engine.synth_c.note_off(note),
            _ => return,
        }
    }
}

/// Note Off on one layer, past the engine's held keys.
fn release_direct(engine: &mut Stage4Engine, layer: LayerId, note: u8) {
    match layer {
        LayerId::OrganA => engine.organ_a.note_off(note),
        LayerId::OrganB => engine.organ_b.note_off(note),
        LayerId::PianoA => engine.piano_a.note_off(note),
        LayerId::PianoB => engine.piano_b.note_off(note),
        LayerId::SynthA => engine.synth_a.note_off(note),
        LayerId::SynthB => engine.synth_b.note_off(note),
        LayerId::SynthC => engine.synth_c.note_off(note),
    }
}

/// A Choke silences the note, so a key without a damper is damped too.
fn choke_piano(piano: &mut PianoLayer, note: u8) {
    piano.note_off(note);
    piano.damp_top_key(note);
}

/// Converts a NIH-plug `NoteEvent<()>` to `nord_core::midi::MidiEvent`.
pub fn to_core_midi_event(event: &NoteEvent<()>) -> Option<CoreMidiEvent> {
    match *event {
        NoteEvent::NoteOn {
            channel,
            note,
            velocity,
            ..
        } => {
            let vel = ((velocity * 127.0).round() as u8).min(127);
            if vel == 0 {
                Some(CoreMidiEvent::NoteOff {
                    channel,
                    note,
                    velocity: 0,
                })
            } else {
                Some(CoreMidiEvent::NoteOn {
                    channel,
                    note,
                    velocity: vel,
                })
            }
        }
        NoteEvent::NoteOff {
            channel,
            note,
            velocity,
            ..
        } => Some(CoreMidiEvent::NoteOff {
            channel,
            note,
            velocity: ((velocity * 127.0).round() as u8).min(127),
        }),
        NoteEvent::Choke { channel, note, .. } => Some(CoreMidiEvent::NoteOff {
            channel,
            note,
            velocity: 0,
        }),
        NoteEvent::MidiCC {
            channel, cc, value, ..
        } => Some(CoreMidiEvent::ControlChange {
            channel,
            controller: cc,
            value: ((value * 127.0).round() as u8).min(127),
        }),
        NoteEvent::MidiChannelPressure {
            channel, pressure, ..
        } => Some(CoreMidiEvent::ChannelAftertouch {
            channel,
            pressure: ((pressure * 127.0).round() as u8).min(127),
        }),
        NoteEvent::PolyPressure {
            channel,
            note,
            pressure,
            ..
        } => Some(CoreMidiEvent::PolyAftertouch {
            channel,
            note,
            pressure: ((pressure * 127.0).round() as u8).min(127),
        }),
        NoteEvent::MidiProgramChange {
            channel, program, ..
        } => Some(CoreMidiEvent::ProgramChange { channel, program }),
        NoteEvent::MidiPitchBend { channel, value, .. } => Some(CoreMidiEvent::PitchBend {
            channel,
            value: (value.clamp(0.0, 1.0) * 16383.0).round() as u16,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression for `clap-validator` `process-note-wildcard` (key -1 arrives as 255).
    #[test]
    fn wildcard_keys_are_dropped_in_every_routing_mode() {
        let params = Stage4Params::default();
        for mode in [
            MidiRoutingMode::OmniSplit,
            MidiRoutingMode::MultitimbralPerLayer,
        ] {
            let mut engine = Stage4Engine::new(48_000.0);
            for channel in 0..8u8 {
                for event in [
                    NoteEvent::NoteOn {
                        timing: 0,
                        voice_id: None,
                        channel,
                        note: 255,
                        velocity: 0.8,
                    },
                    NoteEvent::NoteOff {
                        timing: 0,
                        voice_id: None,
                        channel,
                        note: 255,
                        velocity: 0.0,
                    },
                    NoteEvent::Choke {
                        timing: 0,
                        voice_id: None,
                        channel,
                        note: 255,
                    },
                ] {
                    route_plugin_event(&mut engine, &params, mode, event);
                }
            }
            let mut l = [0.0f32; 32];
            let mut r = [0.0f32; 32];
            engine.process_block(&mut l, &mut r);
            assert!(l.iter().chain(&r).all(|s| *s == 0.0), "{mode:?} sounded");
        }
    }

    /// All Notes Off, All Sound Off and Choke damp a piano note ringing without a damper.
    #[test]
    fn channel_mode_and_choke_damp_the_ringing_top_notes() {
        let params = Stage4Params::default();
        let control = |cc| NoteEvent::MidiCC {
            timing: 0,
            channel: 2,
            cc,
            value: 0.0,
        };
        let choke = NoteEvent::Choke {
            timing: 0,
            voice_id: None,
            channel: 2,
            note: 96,
        };
        let multi = MidiRoutingMode::MultitimbralPerLayer;
        for (mode, event) in [
            (multi, control(cc::ALL_NOTES_OFF)),
            (multi, control(cc::ALL_SOUND_OFF)),
            (multi, choke),
            (MidiRoutingMode::OmniSplit, choke),
        ] {
            let mut engine = Stage4Engine::new(48_000.0);
            let sound = nord_core::piano::top_keys::synthetic_top_sound();
            engine.piano_a.set_sound(Some(sound));
            engine.piano_a.note_on(96, 100);
            engine.piano_a.note_off(96);
            assert!(engine.piano_a.ringing_voices(96) > 0);
            route_plugin_event(&mut engine, &params, mode, event);
            assert_eq!(engine.piano_a.ringing_voices(96), 0, "{mode:?} {event:?}");
        }
    }

    #[test]
    fn pitch_bend_event_maps_to_14_bit_value() {
        let bend = |value| NoteEvent::MidiPitchBend {
            timing: 0,
            channel: 1,
            value,
        };
        assert_eq!(
            to_core_midi_event(&bend(1.0)),
            Some(CoreMidiEvent::PitchBend {
                channel: 1,
                value: 16383
            })
        );
        assert_eq!(
            to_core_midi_event(&bend(0.0)),
            Some(CoreMidiEvent::PitchBend {
                channel: 1,
                value: 0
            })
        );
    }

    #[test]
    fn test_to_core_midi_event_conversion() {
        let note_on = NoteEvent::NoteOn {
            timing: 10,
            voice_id: None,
            channel: 2,
            note: 64,
            velocity: 0.8,
        };
        assert_eq!(
            to_core_midi_event(&note_on),
            Some(CoreMidiEvent::NoteOn {
                channel: 2,
                note: 64,
                velocity: 102
            })
        );

        let cc_evt = NoteEvent::MidiCC {
            timing: 20,
            channel: 0,
            cc: 1,
            value: 0.5,
        };
        assert_eq!(
            to_core_midi_event(&cc_evt),
            Some(CoreMidiEvent::ControlChange {
                channel: 0,
                controller: 1,
                value: 64
            })
        );

        let prog_evt = NoteEvent::MidiProgramChange {
            timing: 0,
            channel: 1,
            program: 42,
        };
        assert_eq!(
            to_core_midi_event(&prog_evt),
            Some(CoreMidiEvent::ProgramChange {
                channel: 1,
                program: 42
            })
        );
    }

    #[test]
    fn test_multitimbral_channel_routing() {
        let mut engine = Stage4Engine::new(44100.0);
        let params = Stage4Params::default();

        // Send NoteOn on channel 2 -> should target Piano A
        route_plugin_event(
            &mut engine,
            &params,
            MidiRoutingMode::MultitimbralPerLayer,
            NoteEvent::NoteOn {
                timing: 0,
                voice_id: None,
                channel: 2,
                note: 60,
                velocity: 0.9,
            },
        );

        // The firmware reverb (the default since D410) delays the layer output by the routine's
        // 4 DSP frames and the rate converter, so a single 64-frame block can still be silent.
        let mut energy = 0.0f32;
        for _ in 0..8 {
            let mut left = [0.0f32; 64];
            let mut right = [0.0f32; 64];
            engine.process_block(&mut left, &mut right);
            energy += left.iter().map(|s| s * s).sum::<f32>();
        }
        assert!(
            energy > 1e-4,
            "Piano A must generate sound when triggered via channel 2"
        );

        // NoteOff on channel 2
        route_plugin_event(
            &mut engine,
            &params,
            MidiRoutingMode::MultitimbralPerLayer,
            NoteEvent::NoteOff {
                timing: 0,
                voice_id: None,
                channel: 2,
                note: 60,
                velocity: 0.0,
            },
        );
    }

    /// Peak of the next few blocks.
    fn peak(engine: &mut Stage4Engine) -> f32 {
        let (mut l, mut r) = ([0.0f32; 512], [0.0f32; 512]);
        (0..8).fold(0.0f32, |max, _| {
            engine.process_block(&mut l, &mut r);
            l.iter().chain(&r).fold(max, |m, x| m.max(x.abs()))
        })
    }

    fn note_on(channel: u8) -> NoteEvent<()> {
        NoteEvent::NoteOn {
            timing: 0,
            voice_id: None,
            channel,
            note: 60,
            velocity: 0.8,
        }
    }

    #[test]
    fn omni_split_plays_notes_of_any_channel() {
        let params = Stage4Params::default();
        for channel in [0, 1, 9] {
            let mut engine = Stage4Engine::new(48_000.0);
            route_plugin_event(
                &mut engine,
                &params,
                MidiRoutingMode::OmniSplit,
                note_on(channel),
            );
            assert!(peak(&mut engine) > 0.0, "channel {channel}");
        }
    }

    /// OmniSplit merges the channels nothing listens to into one keyboard: the same key from two
    /// of them stays down until both release it, and one channel that lost a Note Off is still
    /// cleared by its next strike (D2143).
    #[test]
    fn omni_split_holds_a_merged_key_until_every_channel_releases_it() {
        let params = Stage4Params::default();
        let mut engine = Stage4Engine::new(48_000.0);
        let mut send = |event| {
            route_plugin_event(&mut engine, &params, MidiRoutingMode::OmniSplit, event);
            engine.telemetry().held_notes[60 >> 5] & (1 << (60 & 31)) != 0
        };
        let off = |channel| NoteEvent::NoteOff {
            timing: 0,
            voice_id: None,
            channel,
            note: 60,
            velocity: 0.0,
        };
        assert!(send(note_on(3)));
        assert!(send(note_on(4)));
        assert!(send(off(3)), "channel 4 still holds it");
        assert!(!send(off(4)));
        assert!(send(note_on(3)));
        assert!(send(note_on(3)), "lost Note Off, struck again");
        assert!(!send(off(3)));
    }

    /// CLAP may release with channel -1 (255 here): it ends the key for every source channel.
    /// A Choke must also leave no hold behind, or the next press of the key is dropped.
    #[test]
    fn wildcard_channel_releases_and_chokes_end_the_key() {
        let params = Stage4Params::default();
        let off = |channel| NoteEvent::NoteOff {
            timing: 0,
            voice_id: None,
            channel,
            note: 60,
            velocity: 0.0,
        };
        let choke = |channel| NoteEvent::Choke {
            timing: 0,
            voice_id: None,
            channel,
            note: 60,
        };
        let omni = MidiRoutingMode::OmniSplit;
        let multi = MidiRoutingMode::MultitimbralPerLayer;
        for (mode, sources, release) in [
            (omni, &[0][..], off(255)),
            (omni, &[3, 4], off(255)),
            (omni, &[0], choke(255)),
            (omni, &[3, 4], choke(255)),
            (multi, &[9], off(255)),
            (multi, &[9], choke(255)),
            (multi, &[9], choke(9)),
        ] {
            let mut engine = Stage4Engine::new(48_000.0);
            for &channel in sources {
                route_plugin_event(&mut engine, &params, mode, note_on(channel));
            }
            route_plugin_event(&mut engine, &params, mode, release);
            let held = engine.telemetry().held_notes[60 >> 5] & (1 << (60 & 31)) != 0;
            assert!(!held, "{mode:?} {sources:?} {release:?}");
        }
        // A key played directly on a layer channel (Organ A) is released by the wildcard too.
        for release in [off(255), choke(255)] {
            let mut engine = Stage4Engine::new(48_000.0);
            route_plugin_event(&mut engine, &params, multi, note_on(0));
            assert!(peak(&mut engine) > 1e-4);
            route_plugin_event(&mut engine, &params, multi, release);
            for _ in 0..50 {
                peak(&mut engine);
            }
            let tail = peak(&mut engine);
            assert!(tail < 1e-4, "{release:?} left {tail}");
        }
    }

    fn note(channel: u8) -> CoreMidiEvent {
        CoreMidiEvent::NoteOn {
            channel,
            note: 60,
            velocity: 100,
        }
    }

    #[test]
    fn omni_keeps_the_channels_a_layer_or_the_aux_keyboard_listens_to() {
        let mut engine = Stage4Engine::new(48_000.0);
        engine.set_layer_channel(LayerId::SynthA, Some(5));
        engine.aux_kb.enabled = true;
        engine.aux_kb.layers[LayerId::PianoA as usize] = true;
        let aux = engine.aux_kb.channel.expect("default aux channel");
        for channel in [4, aux] {
            assert_eq!(omni(&engine, note(channel)), note(channel));
        }
        assert_eq!(omni(&engine, note(8)), note(0));
    }

    #[test]
    fn omni_moves_controllers_but_not_program_selection() {
        let engine = Stage4Engine::new(48_000.0);
        let control = |channel, controller| CoreMidiEvent::ControlChange {
            channel,
            controller,
            value: 64,
        };
        let bend = |channel| CoreMidiEvent::PitchBend {
            channel,
            value: 9000,
        };
        let touch = |channel| CoreMidiEvent::ChannelAftertouch {
            channel,
            pressure: 64,
        };
        let program = CoreMidiEvent::ProgramChange {
            channel: 8,
            program: 3,
        };
        assert_eq!(
            omni(&engine, control(8, cc::MOD_WHEEL)),
            control(0, cc::MOD_WHEEL)
        );
        assert_eq!(omni(&engine, bend(8)), bend(0));
        assert_eq!(omni(&engine, touch(8)), touch(0));
        assert_eq!(omni(&engine, program), program);
        for select in [cc::BANK_SELECT_MSB, cc::BANK_SELECT_LSB] {
            assert_eq!(omni(&engine, control(8, select)), control(8, select));
        }
    }

    #[test]
    fn host_poly_pressure_reaches_the_aftertouch_source_from_any_channel_in_omni() {
        let params = Stage4Params::default();
        let poly = NoteEvent::PolyPressure {
            timing: 0,
            voice_id: None,
            channel: 4,
            note: 60,
            pressure: 1.0,
        };
        let expected = CoreMidiEvent::PolyAftertouch {
            channel: 4,
            note: 60,
            pressure: 127,
        };
        assert_eq!(to_core_midi_event(&poly), Some(expected));
        let mut engine = Stage4Engine::new(48_000.0);
        route_plugin_event(&mut engine, &params, MidiRoutingMode::OmniSplit, poly);
        assert_eq!(engine.morph_controllers.aftertouch, 0.0, "opt-in");
        engine.appendix_midi_cc = true;
        route_plugin_event(&mut engine, &params, MidiRoutingMode::OmniSplit, poly);
        assert_eq!(engine.morph_controllers.aftertouch, 1.0);
    }

    /// Issue #929: a host track channel other than the Global one must still sweep the pedal.
    #[test]
    fn omni_split_takes_the_control_pedal_from_any_channel() {
        let params = Stage4Params::default();
        let pedal = NoteEvent::MidiCC {
            timing: 0,
            channel: 4,
            cc: cc::CONTROL_PEDAL,
            value: 1.0,
        };
        for (mode, moved) in [
            (MidiRoutingMode::OmniSplit, 1.0),
            (MidiRoutingMode::MultitimbralPerLayer, 0.0),
        ] {
            let mut engine = Stage4Engine::new(48_000.0);
            route_plugin_event(&mut engine, &params, mode, pedal);
            assert_eq!(engine.morph_controllers.control_pedal, moved, "{mode:?}");
        }
    }

    #[test]
    fn all_notes_off_releases_a_note_played_on_a_layer_channel() {
        let params = Stage4Params::default();
        let mode = MidiRoutingMode::MultitimbralPerLayer;
        for controller in [cc::ALL_NOTES_OFF, cc::ALL_SOUND_OFF] {
            let mut engine = Stage4Engine::new(48_000.0);
            let note_on = NoteEvent::NoteOn {
                timing: 0,
                voice_id: None,
                channel: 0,
                note: 60,
                velocity: 0.8,
            };
            route_plugin_event(&mut engine, &params, mode, note_on);
            let cc = NoteEvent::MidiCC {
                timing: 0,
                channel: 0,
                cc: controller,
                value: 0.0,
            };
            route_plugin_event(&mut engine, &params, mode, cc);
            let (mut l, mut r) = ([0.0f32; 512], [0.0f32; 512]);
            for _ in 0..400 {
                engine.process_block(&mut l, &mut r);
            }
            let tail = l.iter().chain(&r).fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(tail < 1e-4, "CC{controller} left {tail}");
        }
    }
}
