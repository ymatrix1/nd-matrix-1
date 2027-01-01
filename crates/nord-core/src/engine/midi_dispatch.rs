//! `Stage4Engine` MIDI dispatch: note routing across layers, splits, channels and controllers.

use super::*;

/// MIDI data bytes are 7 bit. A host can still hand over a wildcard key (CLAP `-1`, seen as 255)
/// or a corrupt controller number; indexing the per-note tables with one would panic on the audio
/// thread (found by `clap-validator` `process-note-wildcard`), so such events are dropped.
fn data_bytes_in_range(event: MidiEvent) -> bool {
    match event {
        MidiEvent::NoteOn { note, .. } | MidiEvent::NoteOff { note, .. } => note < 128,
        MidiEvent::ControlChange { controller, .. } => controller < 128,
        MidiEvent::ProgramChange { program, .. } => program < 128,
        MidiEvent::ChannelAftertouch { .. }
        | MidiEvent::PolyAftertouch { .. }
        | MidiEvent::PitchBend { .. } => true,
    }
}

impl Stage4Engine {
    /// Handles a real-time MIDI event across the 4-zone split router, Morph matrix, and 7 layers.
    pub fn handle_midi(&mut self, event: MidiEvent) {
        let (MidiEvent::NoteOn { channel, .. }
        | MidiEvent::NoteOff { channel, .. }
        | MidiEvent::ControlChange { channel, .. }
        | MidiEvent::ChannelAftertouch { channel, .. }
        | MidiEvent::PolyAftertouch { channel, .. }
        | MidiEvent::ProgramChange { channel, .. }
        | MidiEvent::PitchBend { channel, .. }) = event;
        self.handle_merged_midi(event, channel);
    }

    /// `handle_midi` for an `event` a host moved here from MIDI channel `source` (the plugin's
    /// `OmniSplit`). A key several sources press stays down until each of them releases it.
    ///
    /// ASSUMED: the firmware was run with one channel only
    /// (`docs/research/repeated-note-on.md`); two controllers overlapping a pitch expect the
    /// last release to end it. A run with the same key on two channels would confirm it.
    pub fn handle_merged_midi(&mut self, event: MidiEvent, source: u8) {
        self.midi_in_count = self.midi_in_count.wrapping_add(1);
        // VERIFIED (ARM run, `tools/arm_midi_cc_open.py consumers`): poly key pressure reaches the
        // channel aftertouch handler, which never reads the note; checked by the test
        // `poly_key_pressure_acts_as_channel_aftertouch`. Opt-in (D2004): `--firmware-appendix-cc`.
        let event = match event {
            MidiEvent::PolyAftertouch {
                channel, pressure, ..
            } if self.appendix_midi_cc => MidiEvent::ChannelAftertouch { channel, pressure },
            MidiEvent::PolyAftertouch { .. } => return,
            other => other,
        };
        let channel = match event {
            MidiEvent::NoteOn { channel, .. }
            | MidiEvent::NoteOff { channel, .. }
            | MidiEvent::ControlChange { channel, .. }
            | MidiEvent::ChannelAftertouch { channel, .. }
            | MidiEvent::PolyAftertouch { channel, .. }
            | MidiEvent::ProgramChange { channel, .. }
            | MidiEvent::PitchBend { channel, .. } => channel,
        };
        // A release may carry a wildcard channel (CLAP `-1`, 255 here): it ends the key for
        // every channel and source, or the key would stay down.
        if let MidiEvent::NoteOff { note, .. } = event {
            if source >= 16 && note < 128 {
                return self.release_every_source(note);
            }
        }
        if channel >= 16 || source >= 16 || !data_bytes_in_range(event) {
            return;
        }
        match event {
            MidiEvent::NoteOn { note, velocity, .. } => {
                let channel_idx = channel as usize;
                // A Note On for a key the channel already holds (a lost Note Off) is dropped, so
                // the next Note Off releases it. Velocity 0 is not a strike.
                // VERIFIED (ARM run, OS v1.66, `tools/arm_note_restrike.py`): neither the synth
                // voice event nor the organ or piano key event runs for the second Note On.
                // Port checked by `one_note_off_releases_a_key_struck_again_after_a_lost_note_off`.
                if velocity > 0 {
                    let down = self.key_is_down(channel_idx, note);
                    let sources = &mut self.key_sources[channel_idx][usize::from(note)];
                    if down {
                        *sources |= 1 << source;
                        return;
                    }
                    *sources = 1 << source;
                }
                let shift = self.incoming_transpose(channel);
                let Some(sounding) = self.transposed_note_by(note, shift) else {
                    return;
                };
                let restarts_clock = velocity > 0 && self.key_restarts_clock();
                let mut recipients = 0u8;
                for layer in LayerId::ALL {
                    if !self.scene.is_layer_active(layer) {
                        continue;
                    }
                    let Some(route) = self.route_for(layer, channel) else {
                        continue;
                    };
                    let split_gain = if route == NoteRoute::Global {
                        let tested = if self.zone_transposed_key {
                            sounding
                        } else {
                            note
                        };
                        self.keybed_gain(layer, tested)
                    } else {
                        1.0
                    };
                    if split_gain <= 0.0 || self.echo_blocks(layer, route) {
                        continue;
                    }
                    recipients |= 1 << (layer as u8);
                    self.clear_held(layer, sounding);
                    self.layer_note_on(layer, sounding, velocity, route, split_gain);
                }
                if recipients != 0 {
                    if restarts_clock {
                        self.restart_master_clock();
                    }
                    self.held_transpose[channel_idx][note as usize] = shift;
                }
                for layer in LayerId::ALL {
                    if recipients & (1 << (layer as u8)) != 0 {
                        self.keys_held[channel_idx][note as usize][layer as usize] = true;
                    }
                }
            }
            MidiEvent::NoteOff { note, .. } => self.source_note_off(channel, note, source),
            MidiEvent::ControlChange {
                controller, value, ..
            } => {
                // Channel mode messages act on the channel they arrive on, Global or not.
                match controller {
                    cc::ALL_SOUND_OFF => return self.all_sound_off(channel),
                    cc::ALL_NOTES_OFF => return self.all_notes_off(channel),
                    _ => {}
                }
                if self.aux_kb.listens_on(channel) && controller == cc::SUSTAIN_PEDAL {
                    self.set_sustain_cc(PedalSource::Aux, value);
                }
                if self.global_midi_channel != Some(channel) {
                    return;
                }
                if !self.accept_global_cc(controller, value) {
                    return;
                }
                if self.appendix_cc(controller, value) {
                    return;
                }
                let norm = f32::from(value.min(127)) / 127.0;
                match controller {
                    cc::MOD_WHEEL => {
                        self.morph_controllers.mod_wheel = norm;
                        self.extern_forward_device(ExternDevice::ModWheel, value);
                    }
                    cc::CONTROL_PEDAL => {
                        self.set_control_pedal(norm);
                        self.extern_forward_device(ExternDevice::ControlPedal, value);
                    }
                    cc::PUMP_PEDAL => self.set_pump_pedal(norm),
                    cc::ORGAN_SWELL => {
                        self.set_swell_pedal(norm);
                        let device = if self.pedals.swell_func == SwellFunc::Volume {
                            ExternDevice::VolumePedal
                        } else {
                            ExternDevice::SwellPedal
                        };
                        self.extern_forward_device(device, value);
                    }
                    // Layer faders: the raw 0..127 value is the layer level, whatever the focus
                    // (VERIFIED run, `tools/arm_midi_cc.py`, `docs/research/midi-cc-firmware.md`).
                    cc::ORGAN_LAYER_A_LEVEL => self.set_layer_level_cc(LayerId::OrganA, norm),
                    cc::ORGAN_LAYER_B_LEVEL => self.set_layer_level_cc(LayerId::OrganB, norm),
                    cc::PIANO_LAYER_A_LEVEL => self.set_layer_level_cc(LayerId::PianoA, norm),
                    cc::PIANO_LAYER_B_LEVEL => self.set_layer_level_cc(LayerId::PianoB, norm),
                    cc::SYNTH_LAYER_A_LEVEL => self.set_layer_level_cc(LayerId::SynthA, norm),
                    cc::SYNTH_LAYER_B_LEVEL => self.set_layer_level_cc(LayerId::SynthB, norm),
                    cc::SYNTH_LAYER_C_LEVEL => self.set_layer_level_cc(LayerId::SynthC, norm),
                    cc::DRAWBAR_1_16..=cc::DRAWBAR_9_1 => {
                        let idx = (controller - cc::DRAWBAR_1_16) as usize;
                        let step = ((norm * 8.0).round() as u8).min(8);
                        // the physical bar always moves; the stored preset only follows in Preset mode
                        self.organ_a.live_drawbars[idx] = step;
                        if !self.organ_a.drawbar_live {
                            self.organ_a.drawbars[idx] = step;
                        }
                    }
                    cc::SUSTAIN_PEDAL => self.set_sustain_cc(PedalSource::Global, value),
                    // CC66 / CC67 stand for the TP-2 Middle / Left pedals; the defaults
                    // (Sostenuto / Una Corda) behave exactly as the direct piano calls did.
                    cc::SOSTENUTO_PEDAL => {
                        self.triple_pedal(TripleUnit::Tp2, TriplePedal::Middle, value)
                    }
                    cc::SOFT_PEDAL => self.triple_pedal(TripleUnit::Tp2, TriplePedal::Left, value),
                    cc::VOLUME => {
                        // Volume pedal of the Dev group (manual p.62): scales the master mix
                        // like a swell pedal set to Volume. `ASSUMED` linear by default; the firmware
                        // taper is opt-in (`--firmware-volume-law`, D495).
                        self.pedals.volume = norm;
                        self.extern_forward_device(ExternDevice::VolumePedal, value);
                    }
                    cc::SYNTH_FILTER_CUTOFF => {
                        for m in &mut self.synth_cutoff_morph {
                            m.base = norm;
                        }
                    }
                    cc::SYNTH_FILTER_RESONANCE => {
                        for m in &mut self.synth_morph {
                            m.resonance.base = norm;
                        }
                        self.synth_a.resonance = norm;
                        self.synth_b.resonance = norm;
                        self.synth_c.resonance = norm;
                    }
                    cc::ROTARY_SPEED => {
                        let spd = if value >= 64 {
                            RotarySpeed::Fast
                        } else {
                            RotarySpeed::Slow
                        };
                        self.organ_a.rotary_speed = spd;
                        self.organ_b.rotary_speed = spd;
                    }
                    cc::LAYER_SCENE => {
                        self.scene.scene_2_active = value >= 64;
                    }
                    cc::MOD1_AMOUNT => {
                        // `ASSUMED`: every layer's Mod 1. The manual edits one Mod 1 set per FX-focused layer
                        // (CC31); the engine has no FX focus state to select it by yet.
                        for chain in self.fx_chains.iter_mut() {
                            chain.turn_mod1_amount(norm);
                        }
                    }
                    cc::MASTER_COMPRESSOR => {
                        self.master_bus.compressor_amount = norm;
                    }
                    _ => self.firmware_cc(controller, value),
                }
            }
            MidiEvent::ChannelAftertouch { pressure, .. } => {
                if self.global_midi_channel == Some(channel) && self.midi_menu.dev.receives() {
                    self.morph_controllers.aftertouch = f32::from(pressure.min(127)) / 127.0;
                    self.extern_forward_device(ExternDevice::Aftertouch, pressure.min(127));
                }
            }
            // turned into channel aftertouch above
            MidiEvent::PolyAftertouch { .. } => {}
            MidiEvent::ProgramChange { program, .. } => {
                if self.global_midi_channel == Some(channel) {
                    self.receive_program_change(program);
                }
            }
            MidiEvent::PitchBend { value, .. } => {
                if self.aux_kb.listens_on(channel) {
                    self.set_pitch_bend(PedalSource::Aux, value);
                }
                if self.global_midi_channel == Some(channel) && self.midi_menu.dev.receives() {
                    self.set_pitch_bend(PedalSource::Global, value);
                }
            }
        }
    }

    /// A level CC moves the fader; morph offsets on the level stay.
    fn set_layer_level_cc(&mut self, layer: LayerId, norm: f32) {
        self.layer_levels[layer as usize].base = norm;
    }

    /// Whether any layer holds the key `note` of `channel`.
    fn key_is_down(&self, channel: usize, note: u8) -> bool {
        self.keys_held[channel][usize::from(note)].contains(&true)
    }

    /// `source` lets go of `note`: on `channel`, and on any channel it was merged onto when it
    /// pressed (the host's routing can change while the key is down). A key another source still
    /// holds stays down.
    fn source_note_off(&mut self, channel: u8, note: u8, source: u8) {
        let bit = 1u16 << source;
        for held_on in 0..16u8 {
            let sources = &mut self.key_sources[usize::from(held_on)][usize::from(note)];
            if held_on != channel && *sources & bit == 0 {
                continue;
            }
            *sources &= !bit;
            if *sources == 0 {
                self.handle_note_off(held_on, note);
            }
        }
    }

    /// The key release of `note` on every channel, whoever holds it.
    fn release_every_source(&mut self, note: u8) {
        for channel in 0..16u8 {
            self.key_sources[usize::from(channel)][usize::from(note)] = 0;
            self.handle_note_off(channel, note);
        }
    }

    /// The key release of `(channel, note)` on every layer that took the key down.
    pub(super) fn handle_note_off(&mut self, channel: u8, note: u8) {
        let channel_idx = usize::from(channel);
        let was_held = self.key_is_down(channel_idx, note);
        if was_held {
            self.clock_key_released();
        }
        for layer in LayerId::ALL {
            let held = &mut self.keys_held[channel_idx][usize::from(note)][layer as usize];
            if !std::mem::take(held) {
                continue;
            }
            let held_on_any_channel = self
                .keys_held
                .iter()
                .any(|notes| notes[usize::from(note)][layer as usize]);
            if !held_on_any_channel {
                let sounding = self.sounding_note(channel_idx, note);
                self.release_or_hold(layer, sounding);
            }
        }
        if was_held {
            self.clock_hold_ended();
        }
    }

    /// `velocity` is the received one: the Aux curve of `route` is applied here (Extern layers
    /// apply their own curves to it).
    pub(super) fn layer_note_on(
        &mut self,
        layer: LayerId,
        note: u8,
        velocity: u8,
        route: NoteRoute,
        gain: f32,
    ) {
        if let Some(i) = self.extern_index(layer) {
            // Crossfade gain scales the transmitted velocity; exactly 1.0 outside crossfades.
            let v = (f32::from(velocity) * gain).round().clamp(1.0, 127.0) as u8;
            self.extern_key_on(i, note, v, route);
            return;
        }
        let positions = self.aux_positions(velocity, route);
        match layer {
            LayerId::PianoA => self.piano_a.set_note_positions(note, positions),
            LayerId::PianoB => self.piano_b.set_note_positions(note, positions),
            _ => {}
        }
        let velocity = match route {
            NoteRoute::Aux => self.aux_velocity(velocity),
            _ => velocity,
        };
        if matches!(
            layer,
            LayerId::OrganA | LayerId::OrganB | LayerId::PianoA | LayerId::PianoB
        ) {
            self.apply_zone_octave_limits();
        }
        match layer {
            LayerId::OrganA | LayerId::OrganB if self.defer_organ_note(layer, note, gain) => {}
            LayerId::OrganA => self.organ_a.note_on_with_gain(note, gain),
            LayerId::OrganB => self.organ_b.note_on_with_gain(note, gain),
            LayerId::PianoA => self.piano_a.note_on_with_gain(note, velocity, gain),
            LayerId::PianoB => self.piano_b.note_on_with_gain(note, velocity, gain),
            LayerId::SynthA => self.synth_note_on(0, note, velocity, gain),
            LayerId::SynthB => self.synth_note_on(1, note, velocity, gain),
            LayerId::SynthC => self.synth_note_on(2, note, velocity, gain),
        }
        if matches!(layer, LayerId::SynthA | LayerId::SynthB | LayerId::SynthC) {
            self.limit_synth_pool();
        }
    }

    pub(super) fn layer_note_off(&mut self, layer: LayerId, note: u8) {
        match layer {
            LayerId::OrganA => self.organ_a.note_off(note),
            LayerId::OrganB => self.organ_b.note_off(note),
            LayerId::PianoA => self.piano_a.note_off(note),
            LayerId::PianoB => self.piano_b.note_off(note),
            LayerId::SynthA => self.synth_a.note_off(note),
            LayerId::SynthB => self.synth_b.note_off(note),
            LayerId::SynthC => self.synth_c.note_off(note),
        }
    }

    #[cfg(test)]
    pub(super) fn note_recipients_for_test(&self, channel: u8, note: u8) -> u8 {
        self.keys_held[channel as usize][note as usize]
            .iter()
            .enumerate()
            .fold(
                0,
                |mask, (layer, held)| {
                    if *held {
                        mask | (1 << layer)
                    } else {
                        mask
                    }
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_channel_is_ignored() {
        let mut e = Stage4Engine::new(48_000.0);
        e.handle_midi(MidiEvent::NoteOn {
            channel: 16,
            note: 60,
            velocity: 100,
        });
        assert_eq!(e.note_recipients_for_test(0, 60), 0);
    }

    /// Regression for `clap-validator` `process-note-wildcard`: a wildcard key (255) used to
    /// index past the 128-entry hold table and panic on the audio thread.
    #[test]
    fn out_of_range_data_bytes_are_dropped_without_panicking() {
        let mut e = Stage4Engine::new(48_000.0);
        for note in [128u8, 200, 255] {
            e.handle_midi(MidiEvent::NoteOn {
                channel: 0,
                note,
                velocity: 100,
            });
            e.handle_midi(MidiEvent::NoteOff {
                channel: 0,
                note,
                velocity: 0,
            });
        }
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller: 255,
            value: 10,
        });
        e.handle_midi(MidiEvent::ProgramChange {
            channel: 0,
            program: 200,
        });
        let mut l = [0.0f32; 64];
        let mut r = [0.0f32; 64];
        e.process_block(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|s| *s == 0.0), "nothing may sound");
        // A valid note still works afterwards.
        e.handle_midi(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        assert_ne!(e.note_recipients_for_test(0, 60), 0);
    }
}
