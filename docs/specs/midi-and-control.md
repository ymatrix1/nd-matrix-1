# MIDI Implementation & Control Surface Specification

## 1. Scope

Specifies the MIDI Control Change (`CC`), Bank Select, Program Change, and Aftertouch mapping for the ND Matrix 1 (`NordStage4` / `MIDIOutKeyboard` in firmware).

Implemented in [`crates/nord-core/src/midi.rs`](../../crates/nord-core/src/midi.rs) and [`crates/nord-core/src/engine/`](../../crates/nord-core/src/engine/mod.rs).

---

## 2. Channel Modes

MIDI channels are represented internally as `0..15` and displayed to users as channels `1..16`.

1. **Global Channel (Default Ch 1; `Off` supported):** Receives notes through the active Layer Scene and keybed split router. Global control messages are processed only on this channel. Setting it to `Off` disables global-channel input.
2. **Layer Channels (Default `Off` per layer):** Each Organ, Piano, and Synth layer can receive notes on its own assigned channel (`1..16` or `Off`). Layer-channel notes target that layer directly and bypass keybed split assignments. The target layer must be active in the current Layer Scene. `Off` disables that layer's direct MIDI input. If a channel is assigned to multiple layers, each matching active layer receives the note.
3. **Channel ownership:** Note Off is matched to the same MIDI channel and the layer recipients recorded for Note On. This prevents a release on one channel from releasing another channel's held pitch.

These channel roles follow the [Nord Stage 4 User Manual, OS v1.6x](https://www.nordkeyboards.com/wt/documents/951/Nord%20Stage%204%20User%20Manual%20v1.6X-Edition-N.pdf), MIDI chapter. The hardware also provides per-section `Sect On` settings, a separate Aux KB channel, MIDI receive filters, and NRPN support; those controls are outside this channel-routing change.

In this engine, incoming CC and channel aftertouch affect global controls only when received on the configured Global Channel. The Ctrl / Dev / PC / Type receive filters of the MIDI menu apply to the Global channel only (section 2b); per-layer-channel CC/NRPN filters are not modeled. Aux KB routing is described in section 2a.

## 2a. Aux KB, pedals, pitch stick and Extern (Phase 6b B9d, `ns4-ymci`)

Source: manual OS v1.6x p.21-22, p.26-28, p.43-47, p.55-56, p.59-64. Code: `engine/aux_kb.rs`, `engine/pedals.rs`, `engine/pedal_assign.rs`, `engine/extern_out.rs`, `midi.rs` (`MidiEvent::PitchBend`).

| Area | Behaviour | Status |
|---|---|---|
| Aux KB | `AuxKb { enabled, channel (default 16), layers[7], curve }`. A layer in Aux KB mode ignores the Global channel (internal keybed) and answers only the Aux KB channel, bypassing keyboard zones. Direct layer channels still win. | Manual p.43-45 |
| Aux KB panel LED | `Stage4Engine::set_layer_aux(layer, on)` (`engine/zone_assign.rs`) sets `layers[i]` and, when switching on, `enabled`; the Organ / Piano Aux KB LEDs (`aux_led.a/b`) send it via `OrganEdit::AuxKb` / `PianoEdit::AuxKb` and display the UI flag until telemetry reads the routing back | switch-on enabling `ASSUMED` |
| Aux curve | Soft/Medium/Hard: identity for Medium, power law 0.7 / 1.4 otherwise | `ASSUMED` exponents |
| SUSTPED | Per layer. On for Piano A/B and, since D1314, for the three Synth layers in the engine, the offline renders, the app and the plugin; a loaded program's own Synth SUSTPED bits win (`cbin::synth_sustain`, firmware default on, D97). The two Organ layers follow the loaded program's own SUSTPED bits (`engine/organ_sustain.rs`, firmware default off, [organ-sustped](../research/organ-sustped.md)); without a program they are off until Shift + Layer A. `--legacy-organ-sustain-pedal` (also `--legacy-all`) keeps them off at a load. Organ and Synth layers defer note release while the pedal is down (`held` bitmask, no allocation); Pianos use their damper model. `--legacy-synth-sustain-pedal` (also `--legacy-all`) keeps the Synth layers released. A program load or an option change that turns a Synth layer's SUSTPED off releases its deferred notes at once, without waiting for a pedal event. The plugin's `ped_sustped_{5,6,7}` parameters default to on (`aux_pedal_params.rs`) | Manual p.18, p.28; [synth-sustped](../research/synth-sustped.md) |
| Aux sustain/bend | `CC64` and pitch bend on the Aux KB channel reach Aux layers regardless of SUSTPED/PSTICK; the internal pedal needs the flag | Manual p.45 |
| Half pedaling | Sustain value `>= 64` = down. Between 20 % and 50 % depth the Pianos use the slow soft-release decay (`PianoLayer::damper_half`) | Manual p.26; band and mapping `ASSUMED`. The firmware MIDI path acts only on the CC64 values 0, 64 (half) and 127 (full) and ignores the rest ([pedals-firmware](../research/pedals-firmware.md) s3, VERIFIED run); mirrored by default since D279: `Stage4Engine::firmware_cc64`, 64 = half, `--legacy-pedal-cc64` restores the continuous depth |
| Organ / synth hold (opt-in) | `--firmware-sustain-hold` (`Stage4Engine::firmware_sustain_hold`, `engine/sustain_hold.rs`): on SUSTPED layers CC64 = 64 holds, sostenuto holds the keys down or sustain-held at the press, and sostenuto pressed on a full sustain pedal latches it. A second sostenuto press before a release captures nothing and one release ends the hold, also with two pedals assigned to it (that two pedals reach the firmware as plain presses and releases is ASSUMED). SUSTPED switched off releases at once; on a full pedal or a latched sostenuto that counts as the lift. A Mono or Legato synth layer with priority Off releases without returning to a held key when a full pedal lifts or a latched sostenuto is released (VERIFIED run, [synth-voice-mode](../research/synth-voice-mode.md) section 5); half, sostenuto, Low and High return. Since [D1599](../decisions/D1599-synth-voice-pool-on-by-default.md) the default synth voice pool gives every key strike a new synth voice (not in Mono or Legato) (arpeggiator steps reuse theirs, and sample layers keep one voice a key); `--firmware-synth-restrike` does the same for sample layers and under `--legacy-synth-voice-pool`. Both switches are off by default | ARM runs ([synth-sustped](../research/synth-sustped.md) s5, s6): synth and organ VERIFIED |
| Sostenuto, soft | `CC66`, `CC67` on the Global channel stand for the TP-2 Middle / Left pedals and go through `triple_pedal`; with the default assignments (Sostenuto / Una Corda) they drive the Piano layers exactly as before | Manual p.27. Soft pedal as the firmware plays it (D279): binary at 64, acts at the note-on, velocity - 15 plus a level residual |
| Triple Pedal assignments | `triple_pedal(unit, pedal, value)`; `TripleFunc`: Una Corda (Left default), Sostenuto (Middle default), Panel Assigned, Layer Scene Hold/Toggle, Pump, Mst Clk Tap, Synth Vibrato, Program Up/Down, Rotor Hold/Toggle, Control (TP-2 only; the TP-1 menu lists stop before Control, `menus/pedal.rs` `LEFT_TP1` / `MIDDLE_TP1`, manual p.61). Left/Middle of a TP-1 (`SustainPedalType::Tp1`) share the list and are ignored ("Sustain Only") when a TP-2 is attached. Switch functions act on the press edge (`>= 64`); Una Corda, Sostenuto, Pump, Synth Vibrato and Control follow the continuous value. Panel Assigned resolves through `triple.panel_assigned` (Layer Scene II taken as Hold, `ASSUMED`); the panel's Shift+Mst Clk (PEDAL TAP) sets it to Mst Clk Tap (`ProgramEdit::PedalTap`, control inventory section 8). The function list is the manual's (p.60); retailer listings of the TP-2 agree on it (https://www.kirstein.de/en/Pedals-and-Buttons/Clavia-Nord-Triple-Pedal-2.html, https://www.perfectcircuit.com/nord-ntp2-triple-pedal-2.html; `EMPIRICAL`, secondary sources, no behaviour detail) | Manual p.26, p.60 |
| Panel Assigned follow (opt-in) | `--pedal-follows-panel` (`triple.panel_follows`, `engine/pedal_panel.rs`): a Panel Assigned pedal drives every lit panel function at once: PEDAL TAP, Synth Vibrato in PED mode, a Mod 1 Pump in PED mode. With none lit it keeps the `panel_assigned` target (Layer Scene II). Off, it drives that one target only | ASSUMED (manual p.60 "as active on the panel"; several at once and the fallback are assumed) |
| Pump | CC 87 and a pedal set to Pump give `PedalState::pump_value()` `0..1`. By default ([D1792](../decisions/D1792-pump-pedal-reaches-a-ped-pump-by-default.md)) each rise to 64 restarts the firmware routine of a loaded Pump PED (`kFx1Type` 11), and ducks a Mod 1 Pump with PED chosen on the panel (engine model). `--legacy-pump-pedal` turns it off ([fx-wah-pump-pedal](../research/fx-wah-pump-pedal.md)) | VERIFIED CC 87 press (`tools/arm_pump_ped.py`); jack and panel duck shape ASSUMED |
| Synth Vibrato pedal | Writes `SynthLayer::vibrato_ctrl` of all Synth layers (audible in vibrato mode PED) | Manual p.60 |
| Program Up/Down | The engine does not own the program list: `take_program_step()` returns the net presses (`+1` / `-1`) since the last call. `forward_host_requests()` (once per block, GUI callback and plugin `process`) moves them into the `HostRequests` mailbox of the `TelemetryCell`; `BackupLibraryState::poll_results` takes them and `ProgramUi::step_program` loads the neighbouring location (wraps over the 512 locations). Tests `engine_forwards_program_change_and_pedal_steps_to_the_cell`, `host_requests_move_the_program_area_and_send_the_commands` | Manual p.60-61 |
| Mst Clk Tap | `tap_tempo()` (`engine/tap_tempo.rs`): four taps make a tempo, the mean of the last four intervals, at most 240 BPM (`VERIFIED`, ARM; D1617), and retune delay times (an opt-in time cross-fade or Analog glide carries the change, `retune_delay_time`). A gap over 2 s starts again (`ASSUMED`). `--legacy-tap-tempo` (`triple.tap.legacy`) restores the older rule (second tap, last interval, 30..300; panel: seven intervals, 300). Sample-counted, no allocation | Manual p.40, p.60; [master-clock-tap](../research/master-clock-tap.md) |
| Sustain Pedal Type | `SustainPedalType { Sp1, Sp2, Tp1, NormallyOpen, NormallyClosed }` conditions the jack value (Global source only, never Aux KB): `Sp1` / `NormallyOpen` binary, `NormallyClosed` inverted, `Sp2` / `Tp1` continuous. The hardware default is SP-1, but the engine default is `Sp2` so continuous `CC64` half pedaling keeps working and existing renders stay identical. Control / Swell pedal types: next row | Manual p.26, p.60 |
| Control / Swell Pedal Type | `ControlPedalType` (`engine/pedal_jack.rs`, default Nord EP) conditions `CC11` before GAIN. Only Nord SP-2 changes it: `clamp((272 t - 17) / 255, 0, 1)`, 0 over the first 1/16 of travel. Every other Control type and every Swell type converts with one linear law in the firmware and differs only in jack wiring, so they have no effect (`VERIFIED`, `tools/arm_analog_laws.py check`, [panel-analog-inputs](../research/panel-analog-inputs.md) s8; `CC11` as travel is `ASSUMED`). GAIN 1 to 10 is the firmware's `(64 + g) / 64` on the jack sample, `g` = GAIN - 1, saturating at full scale, so at most 73/64; 1 is the identity (`VERIFIED` factor; reference sample without GAIN is `ASSUMED`). On Nord SP-2 the sample falls as the pedal is pressed, so GAIN makes it read lower (`ASSUMED` direction). Both pedals. `--legacy-pedal-gain` (`PedalState::legacy_gain`) restores 1 to 10 times the travel | Manual p.60 |
| Control pedal | `CC11` is the Morph source; `Ctrl + Swell` also drives Swell; GAIN 1 to 10 (law in the row above). A Wah in PED mode follows it; with the opt-in `--fx-wah-ped-rest` a load puts it at the Rate knob position until the pedal moves again | Manual p.60 |
| Swell | `CC4` scales the Organ layers. B3 floor 0.1 (-20 dB, `ASSUMED`); other models reach 0 (linear). Opt-in `--firmware-swell-law` (D495): word `520 v^2 / 2^23` (`VERIFIED`, `CC4`), B3 adds its processor bleed of -20.8 dB (`EMPIRICAL`). Function `Volume` scales the master mix, `Wheel Morph` mirrors the mod wheel | Manual p.22, p.60 |
| Rotor pedal, foot switch | `rotor_pedal(down)` and `foot_switch(down)`; Toggle/Hold; foot switch SW A can run every Pedal menu choice (`FootSwitchFunc::Triple(func)` through `apply_pedal_func`, like SW B; the standalone menu maps all ten choices; the plugin carries them in two parameters: `ped_foot_func` (0 Off, 1-2 Layer Scene Hold / Toggle, 3-4 Rotor Hold / Toggle, range unchanged because widening it would rescale saved automation, `param-ids.snapshot`) and the additive `ped_foot_func_ext` (0..5: none, Pump, Mst Clk Tap, Synth Vibrato, Program Up, Program Down), read only while `ped_foot_func` is 0; the editor row (`menu_table::Conv::FootA`) writes both, setting `ped_foot_func` to 0 for choices 3..7 and clearing the extension for the other choices, and reads both back; menu choice 0, User Assigned, is `Triple(PanelAssigned)` in the standalone but stays Off in the host (`ped_foot_func` 0 with no extension is the default of every saved session), `ASSUMED`); Sustain+Rotor Hold/Toggle on the sustain jack. No MIDI CC exists for these jacks in the manual, so they are API/host-parameter inputs only | Manual p.53, p.61 |
| Pitch stick | `MidiEvent::PitchBend` (14 bit). PSTICK per layer. Range: the Synth PSTICK/RNG setting, a signed entry of the firmware list `1, 2, 3, 4, 5, 7, 10, 12, -12, -24` semitones (default 2; the list is not printed in the manual). Synth bend law (default, `--legacy-synth-pstick-law` restores the linear law with the negative entries inverted): `min(R, 2) |x| + max(R - 2, 0) x^2` semitones, signed as the stick, `x = (value - 8192) / 8192`, `R` the reach of that side; `-12` / `-24` reach 2 up and 12 / 24 down (`VERIFIED`, ARM run, [program-performance](../research/program-performance.md) s5), set through `Stage4Engine::set_pstick_range(i8)` (snaps to the list; `engine/pstick.rs`); a positive value a plugin host writes into `pedals.pstick_range` keeps its pitch. Plugin host parameters: `ped_range_n` stays `1..=12` and `ped_range_inv_n` (`0` use `ped_range`, `1` = -12, `2` = -24) carries the two downward entries; Organ and Piano ignore the setting and bend a fixed 2 semitones (`EMPIRICAL`: manual p.18, p.23; test `organ_and_piano_ignore_the_range_setting`). Applied to every layer: Synth through `SynthLayer::bend_cents`, Organ through `OrganLayer::set_bend_cents` (Legacy wheels scale their phase step, the firmware / B3 / Farfisa / Vox sources add it to Fine Tune) and Piano through `PianoLayer::set_bend_cents` (sampled voices scale the sample step, the harmonic model its frequency); all exactly neutral at centre and with PSTICK off (default), so renders are unchanged. Opt-in `--firmware-bend-law` (D495): `floor((value - 8192) * range * 100 / 8192)` cents (`VERIFIED` piano range 2, `ASSUMED` elsewhere) | Manual p.18, p.28 |
| Extern arpeggiator | **Opt-in, default off** (Settings, MIDI, standalone; `Stage4Engine::set_extern_arp`, D1573): without it an Extern layer sends its plain keys. With it and Arp or Poly on, the keys of an Extern layer go into its arpeggiator (`engine/extern_arp.rs`), which records note events instead of starting voices (`synth/arp_midi.rs`); they leave after the render chunk with the layer's octave shift and velocity curve. A tied note is not struck again. Sustain and sostenuto hold the arpeggio as they hold a sounding layer. Gate mode sends the plain keys (it shapes audio only). Switching Extern off drops the layer's keys. Events have render chunk timing | Manual p.47; hold, tie and Gate behaviour `ASSUMED` |
| Extern mode | A Synth layer with `extern_out.layers[i].enabled` emits MIDI instead of audio. Notes are transposed by `ExternLayer::octave_shift` (no control writes it), or, **opt-in** with `--extern-octave-shift` (`extern_out.panel_octave`, default off, ASSUMED, D1929), by the layer's OCTAVE SHIFT (`SynthLayer::octave_offset`, the control or a loaded program); limited by the keyboard zones (crossfade gain scales velocity) and the sent pitch is remembered so Note Off always matches; PANIC releases them (`extern_all_notes_off`) and the keyboard's own transmitted notes. CC VAL 1/2 (`extern_set_cc_value`), Bank Select + Program Change (`extern_set_program`; `bank_msb` / `bank_lsb` are `Option<u8>`, `None` = "--" Off = the default, no CC0 / CC32 is sent, manual p.64), Send On Load (`extern_send_on_load`, run at the end of `apply_program`, manual p.55, p.64), CC7 from the layer fader (`extern_sync_volume`, run in every render pass, so `render_frames` hosts send it; a program load, section preset load, recall, Undo / Redo or state swap that moves the fader sends it only with Send On Load on), CC64 and pitch bend forwarded when the layer's SUSTPED/PSTICK are on | Manual p.46-47, p.63-64 |
| Output queue | `MidiOutQueue`: fixed 512-entry ring buffer; backends drain with `pop_midi_out()`; overflow drops the newest event and counts it (`dropped()`). No allocation on the audio path | `ASSUMED` capacity |
| Channel helpers | `set_global_channel`, `set_layer_channel`, `set_aux_channel` take panel numbers 1-16 or `None` (Off); `route_for(layer, channel)` resolves `NoteRoute::{Layer, Aux, Global}` | Manual p.62 |

| Extern host parameters (plugin) | Per Extern layer `n` = 1..3: `midix_xon_n` (EXTERN), `midix_xch_n` (channel, 0 = Off), `midix_msb_n` / `midix_lsb_n` (-1 = Off), `midix_prg_n`, `midix_cc1_n` / `midix_cc2_n` (controller numbers), `midix_cv1_n` / `midix_cv2_n` (CC VAL), `midix_sol_n` (Send On Load), `midi_menu_params/extern_layer.rs`. A CC VAL or Program moved while the layer is already Extern is transmitted; switching Extern on, a rebuilt engine or a project load stores the values without sending. A channel change releases the sounding notes on the old channel. Defaults equal `ExternState::default()`. The editor's MIDI page 6, Extern pages 3-7 and 13, EXTERN and the Extern dials write and read these | Manual p.46-47, p.62-64; the send-on-move rule follows the dials, `ASSUMED` for automation |
| Plugin MIDI output | `MIDI_OUTPUT = MidiConfig::MidiCCs`; `process()` drains the queue after every rendered segment (`midi::send_midi_out`, `midi/out.rs`), stamped with the segment's first sample, so arpeggiator events have segment timing. Sends what the engine queues: Extern layers, keyboard transmit, Program Change | tests `events_encode_back_to_the_engine_bytes`, `test_keys_leave_on_the_midi_output`; no DAW was tried |
| Standalone MIDI output | Settings, MIDI, "MIDI OUTPUT PORT" (`audio/midi_out.rs`): `Off` until a port is picked, then saved (`midi_output`). The audio callback drains the engine's queue into a bounded channel; a thread writes it to the port. Leaving a port sends CC64, CC66 and CC123 with value 0 on all 16 channels; quitting the app does not | tests `a_block_sends_what_the_engine_queued`, `leaving_a_port_releases_every_channel`; no device was tried |

Not modelled: TP-2 jack detection. The Extern menu filters and the MIDI menu are in section 2b.

**Program KB Hold** (default since [D1678](../decisions/D1678-program-kb-hold-by-default.md), `Stage4Engine::set_program_kb_hold`, `--legacy-program-kb-hold` turns it off, `engine/program_perf.rs`): a loaded program sets `kb_hold` / `kb_hold_exclude` of each Synth layer (KB Hold on the program, excluded when the layer switch is off). A program without it releases the latched notes.

**Program performance state** (default, `Stage4Engine::set_program_performance`, `--legacy-program-performance` turns it off): a loaded program also sets the PSTICK switches (organ layers share one), the Synth bend ranges, and the KB Hold above even under `--legacy-program-kb-hold`. PANIC and stored snapshots release KB Hold's latched notes. Setting the switch again keeps panel edits (only off to on applies the loaded program). With it on, Undo / Redo and Live recall restore the PSTICK switches and ranges with the program. Bits VERIFIED by firmware recall; the switch off and every range are compared with the ARM; KB Hold on an arpeggiator layer and on a sustained mono layer is compared with the ARM ([program-performance](../research/program-performance.md)).

## 2b. MIDI menu, Extern menu, Output routing, trigger point, SW B (`ns4-zb9o`)

Source: manual OS v1.6x p.46-47, p.55-56, p.58-64. Code: `engine/midi_menu.rs`, `engine/extern_menu.rs`, `engine/output_routing.rs` + `engine/mix.rs`, `engine/organ_trigger.rs`, `engine/foot_switch.rs`. Every default keeps the engine render bit-identical (tests `defaults_are_inert`, `default_routing_is_bit_identical_to_the_stereo_mix`, the existing render-hash tests).

| Area | Behaviour | Status |
|---|---|---|
| Local Control (MIDI 1) | `midi_menu.local_control` (default On, **not** a host parameter: reverts to On at start, manual p.57). `handle_keyboard_midi(event)` is the entry for the instrument's own keys (the plugin editor's on-screen keys use it when Local is Off): it always transmits on the Global channel (queue, `pop_midi_out`) and dispatches to the sound engines only with Local On. `handle_midi` stays MIDI In | Manual p.56, p.61; the standalone keybed, mod wheel and pitch stick send `AudioCommand::Keyboard` (`AudioHandle::send_keyboard_midi`), which runs `handle_keyboard_midi`, so Local Off silences them (tests `local_control_off_silences_the_on_screen_keybed`, `keyboard_commands_obey_local_control_but_midi_in_does_not`); external MIDI keeps `AudioCommand::Midi` / `handle_midi` |
| Sect On (MIDI 3-5) | `midi_menu.sect_on[organ, piano, synth]`: the channel of Layer A addresses every layer of the section (`layer_channel`, used by `route_for`); the B / C own channels are then ignored | Manual p.62 |
| Type / Ctrl / Dev (MIDI 7) | `MidiMode { Off, Send, Receive, SendReceive }`. Dev = pitch bend, mod wheel, aftertouch, sustain, control / swell / volume pedals (CC1, 11, 64, 4, 7; + CC66 / 67, `ASSUMED`). CC7 Volume is received as the volume pedal (`pedals.volume`, master gain, law dB-linear between 9 knots, `VERIFIED`, D495, default since the owner OK of 2026-12-22; `--legacy-volume-law` restores the linear law; the same law on a Swell pedal in Volume function is `ASSUMED`) and filed under Dev for send and receive (test `volume_cc7_is_received_as_a_dev_cc`): receive gates them on the Global channel, send gates their transmission from `handle_keyboard_midi`. Ctrl = every other CC. Type CC only drops the NRPN registers (CC 99 / 98 / 6 / 38) which are otherwise decoded into `take_nrpn()` (no parameter map yet). The Aux KB channel is not filtered | Group list `VERIFIED` p.62; default Ctrl = Send & Receive `VERIFIED` (OS v1.66 `Edt_Sys_kMIDIFilterCtrl`, `tools/verify_midi_menu_pedal_jack.py`) |
| PC / PC Ext (MIDI 8) | Incoming Program Change on the Global channel queues a `ProgramRequest { bank_msb, bank_lsb, program, bank_selected }` (`take_program_change()`; the host owns the program list). Bank MSB 0 / 1 (Program, Live) obey PC, MSB 2-4 (Synth, Piano, Organ presets) obey PC Ext; Bank Select CC0 / CC32 are tracked when either receives and set `bank_selected`. `send_program_change(msb, lsb, pc)` transmits CC0, CC32, PC on the Global channel when the matching mode sends. **Host wiring (standalone GUI and plugin editor, one path):** `forward_host_requests()` posts the request into the `HostRequests` mailbox in the `TelemetryCell`; `BackupLibraryState::poll_results` takes it and `ProgramUi::apply_program_change` selects the location (`bay_program/host_requests.rs`: MSB 0 = Program bank, flat location `LSB * 128 + program`; no Bank Select = the 128-location block of the current program; MSB 1 = Live slot `program` `0..8`; MSB 2-4 = Synth, Piano, Organ presets, opt-in, below). A program loaded from a library slot sends `AudioCommand::SendProgramChange` (CC0 = 0, CC32 = `index / 128`, PC = `index % 128`) unless a received Program Change selected it (`ProgramUi::quiet_pc`, no echo) | Bank table `VERIFIED` p.56; LSB `0..3` for Program / Synth presets and `0` for the others `VERIFIED` p.57 (the earlier text said `0..7`); the `LSB * 128` layout `ASSUMED` (fits the 512 standalone locations); the standalone sends it on the chosen output port (the plugin sends it on its MIDI output, section 2a) |
| Preset and Live Program Change | **Opt-in, default off** (Settings, MIDI; `ProgramUi::preset_pc`). Receive: MSB 2 / 3 / 4 loads the Synth / Piano / Organ preset at `LSB * 128 + program` of the opened backup (Synth 512 locations, Piano and Organ 128); an empty location does nothing. A section with no layer on in the active Layer Scene stays off (the preset's layers are loaded switched off, so switching the section on later does not restore its layer choice, `ASSUMED`). Send: a preset picked here sends its bank and location, a Live slot sends MSB 1; what was selected over MIDI is not sent back. One request waits per preset bank, so the three sections can be changed together; a Program or Live change drops the waiting presets; the host takes one per frame. The Live send has no on-screen control yet. The plugin acts on a request while its editor is open | Manual p.56-57; `LSB * 128` `ASSUMED`; no firmware or hardware check |
| Release velocity | A Note Off from the own keyboard is transmitted with its release velocity; Extern layers send 0; MIDI In ignores it | Manual p.56 |
| Transpose MIDI At (MIDI 9) | `In` (default): the transpose shifts keyboard and incoming MIDI notes, the transmitted keyboard notes stay untransposed. `Out`: transmitted notes are shifted, incoming MIDI notes are not. The keyboard sound and the Aux KB channel are always transposed (p.55); Extern layer output keeps its existing transposition | Manual p.62 |
| Echo Global to Extern Ch (Extern 1) | `extern_menu.echo_global`. Off keeps Global-channel MIDI-In notes from Extern layers; keyboard notes (`handle_keyboard_midi`) always reach them. Engine default On (hardware Off) because the emulator feeds keybed and MIDI In through one path | default `ASSUMED` |
| Keyboard Velocity (Extern 2) | `extern_menu.velocity[3]`: Soft / Mid / Hard through the Aux curve (`AuxVelocityCurve::map`, exponents `ASSUMED`) on transmitted note velocity. With `--firmware-velocity-curves` (`engine/fw_velocity_curves.rs`, default off, D1307): `T_j[C_k[v]]` from the OS update file for Extern out, and `T_6[C_k[v]]` for the velocity an Aux KB note plays at; a piano sound with a level model takes its velocity position of an Aux note from `r8 = C_k[v]` instead ([system-velocity-curves](../research/system-velocity-curves.md)) | Manual p.63; opt-in law `VERIFIED` on the ARM, no hardware check |
| Device MIDI (Extern 8-12) | `extern_menu.devices[3]`: mod wheel (CC1), aftertouch (channel pressure), control pedal (CC11), swell pedal (CC4) and volume pedal (CC7, when the Swell function is Volume) received on the Global channel are forwarded to each enabled Extern layer whose switch is On (default On) | Manual p.64; CC1 / CC7 numbers `ASSUMED` |
| Output routing (Output 1-5) | `OutputRouting { mode, bus_outputs[4], global_out[7], bus[7], trim_db[4] }`, sources Organ, Rotary, Piano A / B, Synth A / B / C. Choices `1-2, 3-4, 1, 2, 3, 4, 12+34` (+ arrow / Auto for B, C and Rotary, which follow the left layer, Rotary Auto the Organ or the first Piano / Synth layer feeding it). Per Program resolves source to bus to output. `render_frame_multi()` and `process_block_multi([&mut [f32]; 4])` return outputs 1-4; `render_frame` / `process_block` stay the Main pair 1-2. A single output carries `(L + R) / 2`. Master bus, Mono Output and global reverb act on the Main pair | choices, defaults, arrows `VERIFIED` p.59; mono sum and Main-only master `ASSUMED`; output trims +/-12 dB are an emulator extra |
| Organ Keyboard Trigger Point (Sound 4) | `organ_trigger.point`: High (default) sounds the organ at once, Low delays Organ note-ons by `LOW_TRIGGER_DELAY_SEC` (8 ms, 16 pending slots, a release before the trigger cancels the note) | choices `VERIFIED` p.58; delay `ASSUMED` |
| Foot Switch SW B (Pedal 6) | `pedals.foot_switch_b` (`FootSwitchB`) and `foot_switch_b(down)`: the ten choices (User Assigned .. Rotor Toggle) run through the same function table as the Triple Pedal (`apply_pedal_func`); User Assigned resolves through the panel assignment. SW A runs the same table through `FootSwitchFunc::Triple` | Manual p.60; User Assigned `ASSUMED` |

**External MIDI clock** (manual p.39-40: it overrides the Master Clock). **Opt-in, default off** (Settings, MIDI; D1573). With it on, the standalone MIDI input measures Timing Clock (`0xF8`) from the port timestamps (`nord_core::midi_clock::MidiClockFollower`: mean of the last beat, a report every 6 clocks, a gap over 0.5 s starts over, range 30..300) and sets the tempo (`AudioCommand::ClockTempo`, not a program edit; the CLK pill follows). After the clock stops the last tempo stays. Start / Stop / Continue are not read. The plugin takes the host transport tempo. All numbers `ASSUMED` ([D1573](../decisions/D1573-external-midi-clock-extern-arp-and-clav-rocker.md)).

Not delivered (see `docs/OPEN-QUESTIONS.md` OQ63 to OQ66): the Appendix II rows without a known number, Program Transpose decoding, the Master Clock KBS values Off and On (Soft restarts the clock, `engine/clock_sync.rs`), Preset browser Cancel revert / Store audition, Live Mode initial copies and the Modern UI LIVE chips.

Host parameters: `midix_*` (MIDI + Extern menus, `midi_menu_params.rs`, Extern sends in section 2a), `outx_*` (Output menu, `output_params.rs`), `menx_*` (trigger point and SW B, `menu_extra_params.rs`); see `docs/HOST_COMPATIBILITY.md`. The plugin keeps one stereo audio port (outputs 1-2); outputs 3-4 are an engine API. No web source changed a value; the manual text is the only source.

---

## 3. Nord Stage 4 MIDI CC Mapping Table

Source: manual OS v1.6x Appendix II (p.68-70), Bank Select p.57, Dev group p.62. Code: `midi.rs` `cc::*` (same tags in the doc comment) and `engine/midi_dispatch.rs`. The Status column uses the provenance tags: `EMPIRICAL` = the manual number, not compared with firmware (the PDF is not in the repository, so the check is the unit tests `engine::tests_cc_map` and `midi::tests::appendix_ii_numbers_are_distinct_and_match_the_manual`, which pin the numbers, not the PDF); `ASSUMED` = no manual evidence (older code, or the compressor rows of the PDF text, which are garbled).

| CC # | Parameter | Range / Encoding | Engine | Status |
|---:|---|---|---|---|
| `0` | Bank Select MSB: `0` Program, `1` Live, `2` Synth, `3` Piano, `4` Organ presets | `0..4` | tracked, see 2b | EMPIRICAL p.56-57 |
| `1` | Modulation Wheel (Morph Source 1) | `0..127` | morph | EMPIRICAL p.62 |
| `4` | Organ Swell Pedal | `0..127` | pedal | EMPIRICAL p.62 |
| `7` | Volume pedal (Dev group) | `0..127` | `pedals.volume` (master gain) | EMPIRICAL number p.62; gain law `ASSUMED`; a change goes through the one-pole the firmware has on the CC7 gate words, 0.005 per DSP pass, about 9 ms (`VERIFIED`, `engine/volume_smooth.rs`; `--legacy-master-volume-step` steps it) |
| `8` | Layer Scene | `0..63` Scene I, `64..127` Scene II | `scene.scene_2_active` | EMPIRICAL p.68 |
| `11` | Control / Expression Pedal (Morph Source 2) | `0..127` | morph | EMPIRICAL p.62 |
| `13`, `14` | Organ Layer A / B level | `0..127` | `layer_levels` base of that layer (morph offsets stay) | VERIFIED number and raw value ([midi-cc-firmware](../research/midi-cc-firmware.md)) |
| `16`..`24` | Organ Drawbars 1-9 (`16'` .. `1'`) | `0..127` (quantized `0..8`) | organ | EMPIRICAL p.68 |
| `32` | Bank Select LSB: Program (Bank A..D) and Synth presets `0..3`, Live / Piano / Organ presets `0` | `0..3` | tracked, see 2b | EMPIRICAL p.57 (the previous table said `0..7`) |
| `34`, `63` | Piano Layer A / B level | `0..127` | as above | VERIFIED, as above |
| `37`, `39`, `43` | Synth Layer B / C / A level | `0..127` | as above | VERIFIED, as above |
| `59` | Synth Filter Frequency | `0..127` | `synth_cutoff_morph[*].base` of all Synth layers | EMPIRICAL p.69 |
| `60` | Synth Filter Resonance | `0..127` | `synth_morph[*].resonance.base` and the layers | EMPIRICAL p.69 |
| `64` | Damper / Sustain Pedal | `0..127` | pedal | EMPIRICAL p.62 |
| `66`, `67` | Sostenuto, Soft (TP-2 Middle / Left) | `0` / `127` | pedal | ASSUMED (filed under Dev) |
| `82` | Organ Layers Focus Scene I | | received, ignored (the engine has no focus state, OQ) | EMPIRICAL number p.69 |
| `85` | Mod 1 Amount | `0..127` | `fx_chains[*].mod1_amount` of all layers | EMPIRICAL number p.69; the manual edits one Mod 1 set per FX-focused layer (CC31), "all layers" `ASSUMED` until the engine has an FX focus state |
| `108` | Rotary Speaker Speed | `<64` Slow, `>=64` Fast | `organ_a/b.rotary_speed` | EMPIRICAL p.69 |
| `115` | Synth Layers Focus Scene I | | received, ignored (as CC82) | EMPIRICAL number p.69 |
| `117` | Compressor Amount | `0..127` | `master_bus.compressor_amount` | EMPIRICAL p.69 (Compressor Amount) |
| `120` | All Sound Off | `0` | channel mode, section 3.1 | Standard MIDI |
| `123` | All Notes Off | `0` | channel mode, section 3.1 | Standard MIDI |

Removed from the table because the manual contradicts them: `25` Organ Model (an NRPN, `2:16`), `40` Piano Model, `59` Filter Type, `100`..`106` layer levels, the old numbers `60` cutoff, `61` resonance, `82` rotary, `85` Scene II, `115` compressor, and the legacy `26`..`31` Organ Vibrato / Percussion, `42` / `44` / `45` Piano, `50` / `51` Synth osc, `71` / `72` Synth amp envelope, `91` / `94` Reverb / Delay numbers (Attack is 68, Release 71, Reverb Amount 113, Delay Dry/Wet 93). NRPNs are in section 3.0.

---

#### 3.0 NRPN (`engine/midi_nrpn.rs`)

Received on the Global channel when Type is CC & NRPN and Ctrl receives. As on the firmware, the value acts once both data bytes (CC6, CC38) have arrived, in either order, and the selection is then used up. A 7-bit value `v` sets `floor(v * n / 128)` of a setting with `n` values; data above 127 is ignored. The focused layer is taken as layer A (`ASSUMED`: the engine has no MIDI focus). VERIFIED (ARM run, [midi-cc-firmware](../research/midi-cc-firmware.md)): numbers, value law and data rules.

| NRPN | Setting |
|---|---|
| 2:16 | Organ model (B3, Vox, Farfisa, Pipe 1, Pipe 2, B3 Bass) |
| 2:18, 21, 22, 23 | Percussion on, third harmonic, fast, soft |
| 2:40..44 | Piano unison, EQ / timbre, Dyn Comp, KB touch, String Res and Soft Release |
| 3:16..19 | Synth voice mode, note priority, unison, vibrato mode |
| 3:32, 33 | Osc envelope velocity, to pitch |
| 3:48..51, 56, 64 | Filter on, drive, KB track, type, amp velocity, filter envelope velocity |
| 3:73, 75, 80, 81 | Arp pattern on, zig zag, LFO shape, LFO destination |

The value-to-choice order of each setting follows the program file decoders; only 3:16 was checked on the DSP. A piano or synth switch that the engine gates behind a program load or firmware option keeps that gate. In the plugin the host parameters can replace these settings, as for the level CCs below.

The same switch receives polyphonic key pressure (`0xA0`) as channel aftertouch of the same value, whatever the key (D2004; [midi-cc-open-controllers](../research/midi-cc-open-controllers.md), `VERIFIED`). It follows the Global channel and the Dev filter. MIDI learn does not take it as a source, and an aftertouch binding does not replace it. `handle_keyboard_midi` does not transmit it (`ASSUMED`).

**Plugin:** before a program load the host parameters are written on every block and replace a level set by CC, as they replace drawbar CCs; after a load it stays until the host moves a level.

**Firmware map:** the ARM accepts many more controllers than this table; the full measured list is [midi-cc-firmware](../research/midi-cc-firmware.md). The engine acts on the undocumented ones of section 3.2, and on request on those of section 3.3.

### 3.1 Channel mode messages (`engine/channel_mode.rs`)

Both act on the channel they arrive on (Global, direct layer or Aux KB), ignore the data byte, do not depend on the Global channel or the MIDI menu receive filters, and do not allocate.

| CC | Behaviour |
|---:|---|
| `123` All Notes Off | A Note Off for every key the channel holds. Sustain, sostenuto and KB Hold apply as to any key release; a key another channel also holds stays down. Extern layers send their Note Offs. |
| `120` All Sound Off | Cuts the voices, release tails included, of every layer the channel plays or still holds a key on, whatever the pedals hold. Voices carry no channel, so such a layer is cut as a whole. The pedal positions stay. Effect tails (delay, reverb) ring out. Extern layers send their Note Offs. |

The plugin's `MultitimbralPerLayer` route plays notes on channels 1 to 7 by calling the layers directly. The engine holds no key for them, so CC123 does not release them.

`ASSUMED` (MIDI 1.0 channel mode messages): no hardware or firmware run.

A Note On (velocity above 0) for a key the channel already holds on any layer is dropped: no retrigger and no new velocity, and the next Note Off releases the key. This covers a lost Note Off (`engine/midi_dispatch.rs`). `VERIFIED` (ARM run, [repeated-note-on](../research/repeated-note-on.md)): the firmware drops it before the organ, piano and synth layers. Holds are one flag per channel, key and layer, not a count. The plugin's `OmniSplit` mode (its default) moves every channel that no layer or Aux KB listens to onto the Global channel first. The engine keeps one bit per source channel for each held key (`handle_merged_midi`, `key_sources`), so a key pressed from several channels stays down until each has released it; a channel's own repeated Note On sets the same bit, so one Note Off from that channel still clears a lost one. A Note Off from a channel that does not hold the key leaves it down, and a channel that stops being merged while holding still releases its hold. All Notes Off, All Sound Off and PANIC release the key whatever the sources. So does a Note Off or Choke with a wildcard channel (CLAP `-1`). A Note Off lost on one channel is not cleared by playing the key on another. `ASSUMED`: the firmware was not run with two channels. An Extern layer sends no second Note On (not measured on the firmware).

### 3.2 Controllers the firmware acts on and the manual does not describe (`engine/firmware_cc.rs`)

Default on (D1836); `--legacy-midi-cc` and `--legacy-all` ignore them. They follow the Global channel and the MIDI menu's Ctrl filter. Evidence: [undocumented-midi-cc](../research/undocumented-midi-cc.md). `param = min + (v * (max - min + 1)) >> 7`.

| CC | Behaviour | Status |
|---:|---|---|
| `10` | Balance of output pairs 1-2 and 3-4: left `min(127 - v, 63) / 63`, right `min(v, 64) / 64`, centre 64 = no change; smoothed like CC7 | law `VERIFIED` (ARM); output pairing and smoothing `ASSUMED` |
| `45` | Synth vibrato rate, `2 + 6 v / 127` Hz | mapping `VERIFIED`; Hz scale is the program decoder's |
| `46` | Synth vibrato amount `0..50` (amount 0..10) | mapping `VERIFIED`; cents law `EMPIRICAL` |
| `58` | Synth Osc Envelope amount `-60..60` | `VERIFIED` |
| `78` | Synth KB Hold, `>= 64` on; off releases latched notes | `VERIFIED` |
| `106` | Amp drive of every rack | mapping `VERIFIED`; scale `ASSUMED` |
| `111` | Organ rotary speaker, `>= 64` on | `VERIFIED` |

`CC45`, `46`, `58` and `106` reach every layer; the firmware writes the focused one (`ASSUMED`). The plugin note above applies here too (`ASSUMED`, not tested in a host).

### 3.3 Appendix II controllers of layer A (`engine/appendix_cc/`)

Opt-in (D1877): `--firmware-appendix-cc`; by default these numbers are ignored. They follow the Global channel and the MIDI menu's Ctrl filter. A value acts on layer A of its section (`ASSUMED`: the engine has no MIDI focus); the pans name their layer. Panel moves are not transmitted.

Numbers and ranges: `VERIFIED` ([midi-cc-firmware](../research/midi-cc-firmware.md), `arm-edit-params.csv`). Value law `param = min + (v * (max - min + 1)) >> 7`: `VERIFIED` for all 128 values of each number ([midi-cc-laws.csv](../research/data/midi-cc-laws.csv)). A value then goes through the conversion a program load uses for the same stored field.

| CC | Setting |
|---:|---|
| `12`, `35`, `44` | Organ, Piano, Synth octave shift, `-6..6`, held to the engine's `-2..2` (Synth `-3..3`) |
| `40`, `41`, `36` | Synth layer A, B, C pan, `-60..60`; ignored under `--legacy-synth-layer-pan` |
| `47`, `55` | Synth tune fine `-50..50` cents, coarse `-24..24` semitones; each keeps the other |
| `48` | Glide |
| `49`, `50`, `51`, `73` | Filter envelope attack, decay, release, amount. A layer whose filter envelope followed the amp envelope starts its own from those values |
| `52`, `53`, `57` | Osc envelope attack, decay, release |
| `54`, `79` | LFO amount, rate (the Master Clock division when the layer runs synced) |
| `56` | Osc Ctrl |
| `68`, `69`, `71` | Amp envelope attack, decay, release |
| `93`, `95` | Delay dry/wet (a switched off delay stays silent) and feedback, every FX chain (`ASSUMED` target) |
| `94` | Delay tempo, `v * 128`, every FX chain |
| `107` | Amp/EQ mid frequency, every FX chain |
| `110` | Rotary drive |
| `74`, `76`, `77` | Arpeggiator rate, range (Gate hardness in Gate mode), run `>= 64`. Run from stopped starts the Arp mode of the stored direction (`ASSUMED`) |

**Plugin:** before a program load the host parameters are written on every block and can replace these values, as for the level CCs (`ASSUMED`, not tested in a host).


## 4. Audio Host and MIDI Event Delivery Specification

Implemented in [`crates/nord-gui/src/audio/`](../../crates/nord-gui/src/audio/mod.rs).

### 4.1 Audio Output Formats & Channel Layout
- **Sample Formats:**
  - `F32` (normalized float `-1.0..1.0`): direct engine floating point output scaled by master volume.
  - `I16` (signed 16-bit PCM `-32767..32767`): clamped and rounded `(sample.clamp(-1.0, 1.0) * 32767.0).round() as i16`.
- **Channel Allocation:**
  - `channels >= 2`: Channel 0 is Stereo Left, Channel 1 is Stereo Right. All surplus channels (`2..channels`) are strictly zeroed (`0.0` / `0`) to prevent uninitialized memory noise.
  - `channels == 1`: Mono downmix averaging `(Left + Right) * 0.5`.

### 4.2 Event Queue & Backpressure Policy
- The `AudioHandle` provides a bounded queue (`bounded(1024)`) connecting MIDI/UI threads to the real-time audio thread.
- **Non-critical events** (continuous controllers, pitch bend, note-on) use non-blocking `try_send` and drop on queue saturation to preserve real-time responsiveness and avoid latency spikes.
- **Critical note-lifecycle events** (`NoteOff`, `AllNotesOff` / `CC123`, `AllSoundOff` / `CC120`, and `SustainPedal(0)` / `CC64=0`) use a retry timeout (`send_timeout`) allowing the audio thread to drain before delivery, ensuring keys and pedal states are never left permanently stuck.

---

## 5. Menu model (`ns4-yfht`)

Manual OS v1.6x ch. 11 (p.57-63) plus Organize (p.45-46) is modelled as toolkit-free data in [`crates/nord-panel/src/menus/`](../../crates/nord-panel/src/menus/mod.rs), one file per menu. A `MenuPage { menu, page, title, items }` holds `MenuItem { id, label, kind, default, manual_page, provenance, binding, note }`; `kind` is `Toggle`, `Enum(choices)`, `Int`, `Float` or `Action`. Binding uses the control-inventory scheme: `Bound("<host id>")` (a `nord-plugin` parameter), `Bound("engine:<path>")` (an engine field without host parameter), `UiOnly(reason)`, `Unsupported(bean)`. Channels use `0 = Off`.

| Menu (SHIFT + Program) | Pages | Items | Notes |
|---|---:|---:|---|
| System (1) | 6 | 6 | transpose, fine tune bound; memory protect, LED, reset, version `UiOnly` |
| Sound (2) | 11 | 11 | all bound |
| Organize (3) | 2 | 11 | Both pages `UiOnly` (act on the in-memory program and preset libraries, sections 5.2 and 5.3) |
| Aux KB (4) | 3 | 5 | all bound to `auxkb_*` |
| Output (5) | 6 | 21 | routing bound to `engine:output_routing.*`; `sys_mono` is the emulator's Mono Output |
| Pedal (6) | 7 | 19 | Func/Gain/Right/Rotor, Triple Pedal and Foot Switch SW A / B bound; jack types `UiOnly` |
| MIDI (7) | 10 | 23 | channels, Local Control, Sect On, Type / Ctrl / Dev, PC / PC Ext and Transpose At bound to `engine:midi_menu.*` |
| Extern (8) | 13 | 37 | all bound (`engine:extern_out.*`, `engine:extern_menu.*`) |

Totals: 58 pages, 133 items; 112 bound, 21 `UiOnly`, 0 `Unsupported` (the last two, Preset Organize, became `UiOnly` with section 5.3; bean `ns4-zb9o`). Tests (`menus/tests.rs`): unique ids, pages `1..n` per menu, defaults match the kind and lie in range, every `Bound` host id or engine path exists in the sources, every `Unsupported` bean exists in `.beans/`.

Provenance: names, ranges, defaults and page numbers come from the manual text (`EMPIRICAL`, not compared with firmware). `ASSUMED`: Program Levels range, 0.5 dB step of the two piano levels, pedal gain default/step, foot switch defaults, Device page order, Preset Organize ranges, section choice and location text. Web sources (names only, no values copied): Stage 3 Sound menu <https://manualshive.com/en/manual/nord/stage-3/1701214?page=20>, Stage 4 user forum <https://www.norduserforum.com/viewtopic.php?p=183703>; they did not change any value.

Wording: page titles, item labels and enum choices were checked against the string pool of the OS v1.66 host firmware (`tools/ns4_oled_strings.py`, [oled-strings-vs-firmware](../research/oled-strings-vs-firmware.md)). Where the firmware text is unambiguous the menus use it (for example `OUTPUT OVERVIEW`, `Organ Keyboard Trig`, `Roland EV7`, `ModWheel MIDI`); the Output pages are titled `Output Routing Mode`, `Bus Output Channels`, `Organ Output Channel`, `Piano Output Channel` and `Synth Output Channel`, and MIDI pages 2 and 7 `Global Channel` and `Control Change Type`. MIDI page 7 names its items `Control Change Type`, `Control Change Mode` and `Device Change Mode` (that the last two label Ctrl and Dev is `ASSUMED`, from the string pool order). The structure stays manual-derived: one item per source and routing mode, so ids are stable, labelled `<source> (Global)` / `<source> (Per Program)` (for example `Organ (Global)`, `Piano A (Per Program)`). The firmware prints values with its own formats (`%d cent`, `%+.1lf dB`), so unit suffixes are no longer part of a label.

### 5.1 Menu screens in the Program bay

**Removed code (TD-37).** The classic-panel button, dial and screen flows described in this section and in 5.x (menu screens, STORE, Organize, Preset Library browse and store) had no caller and were deleted. The data models remain (`MenuUi` values, `UserLibrary`, `PresetLibrary`). The text below records the behaviour to rebuild; the file names it cites may no longer hold it.

Shift+Program 1..8 opens the menu on the Program OLED (`panel/bay_program/menu_screen.rs`, state in `panel/ui_state/menu.rs` as `MenuUi`, behaviour in `bay_program/menu_actions.rs`). Layout: title line, `n/N <page title>`, then one row per item (`>` marks the focus) with its value. PAGE-/PAGE+ (and BANK) step pages and stop at the ends; Program 1-4 are soft buttons that focus an item (an `Action` item runs); on a page with more than four items (Output pages 2 and 5) soft 1-3 are items and soft 4 is `More`. The PROGRAM dial steps the focused item (toggle follows the sign, enum and int clamp, float snaps to its step grid). Shift/Exit leaves; values stay in `ProgramUi::menu`.

| Binding | Behaviour |
|---|---|
| `Bound` | the edit is sent as `ProgramEdit::Settings(SettingsEdit { id, value })` and applied on the DSP thread by `audio/edits/settings/` (plain field writes, no allocation): `GlobalSettings` via `set_global_settings`, `set_program_level_db`, `pedals`, `pedals.triple.set_func`, `aux_kb`, `set_global_channel` / `set_layer_channel` / `set_aux_channel`, `extern_out.layers`, and the `routing.rs` set: `midi_menu`, `extern_menu`, `output_routing`, `organ_trigger`, `pedals.foot_switch_b` |
| `UiOnly` | value kept in `MenuUi` only (LED Intensity, jack types, version info) |
| `Unsupported` | row dimmed and shows the bean id; the dial does nothing |

System page 5 Reset All Settings restores every default and sends the bound ones; it keeps Memory Protect. Memory Protect (page 1, default On, manual p.57) blocks STORE to a bank location with the message "Memory Protect is on"; storing to a Live slot is exempt. STORE AS (Shift+Store, `bay_program/name.rs`) proposes the current name; when a program of that exact name is stored or sits in the opened archive it proposes `Name 2`, `Name 3`, ... instead (an existing ` N` suffix is replaced, the base is cut to the 16-character limit; EMPIRICAL for `NS4 Palette` -> `NS4 Palette 2`, piano-pad video 5:40, the counter rules ASSUMED). The `Cat` soft button cycles the 26 firmware categories (`CATEGORIES`, VERIFIED against `bank0_CODE.bin@0x2BF3C8`) and starts on the category of the program stored at the current location, else `Undefined`.

**Modern UI.** Reset All Settings keeps Memory Protect and the items stored with the program (`menus::stored_per_program`: Aux KB, Extern except Echo Global To Extern Ch, the Per Program bus assignments, Program Levels; manual p.57-58). Memory Protect (default On, and the firmware refuses a Store while it is on: VERIFIED, [arm-oled-render](../research/arm-oled-render.md) s12.2) greys out, in the standalone app, the store buttons of the Save window (also "Update", which only renames or re-files a preset) and the browser's overwrite and delete (context menu and inspector) (tooltip "Store Disabled: Memory Protected (Settings, System)"); a click opens a dialog that leads to Settings, System and never switches the protection off; the plugin keeps presets in the host project and is not gated ([D1880](../decisions/D1880-memory-protect-blocks-save.md)). In Global routing mode the bus card of the Output tab is titled "BUSES INACTIVE" (p.59). The Per Program bus assignments load from the program, show in the Output menu (which also follows recall, Undo and Paste in the standalone), survive the plugin's host parameters unless the bus parameter itself moves, and are stored by STORE (only when changed; [program-recall-fields](../research/program-recall-fields.md)). Extern settings and the Aux KB switch and curve also load from the program and show in their menus and the Synth Extern row (on by default, `--legacy-program-extern`, [D1974](../decisions/D1974-program-extern-and-aux-kb-load-by-default.md)). STORE writes them when changed ([cbin-and-presets](cbin-and-presets.md) section 5.7); the Aux KB layers and the Program Levels offset are not read (OQ108). Extern and the Aux KB switch and curve follow recall, Undo and Paste the same way and are written by a host parameter only when it moves.

Mapping notes: the Aux KB synth choices (`---`, `A--`, `-B-`, `--C`, `AB-`, `A-C`, `-BC`, `ABC`) are mapped to layer masks by label (the host parameter `auxkb_synth` is a plain bitmask, so its index differs for `--C`, `AB-`); pedal Left/Middle and Sustain Type (Pedal pages 3-4) are `Bound` to the `pedal_assign` state; Foot Switch SW A choices without an engine function map to Off; Extern bank `--` (-1) is stored as 0. Previously `Unsupported`, now wired (see the beans): Organ Trigger Point, Output routing, MIDI Local Control / Sect On / Type / Ctrl / Dev / PC / Transpose At, Extern Echo / Velocity / Device MIDI, Pedal SW B.

### 5.2 Organize (Shift+Program 3, manual p.45-46)

Pure functions in [`nord_core::library_ops`](../../crates/nord-core/src/library_ops.rs) work on any bank array (programs and presets): `swap(bank, a, b)` interchanges two locations; `move_item(bank, src, dst)` takes the source out and inserts it at the destination, shifting the locations in between by one towards the source (`rotate_left` when moving down the list, `rotate_right` when moving up); both return `false` and change nothing for equal or out-of-range locations. `OrganizeUndo` keeps one snapshot. Only the manual text is a source (`EMPIRICAL`); the behaviour at the ends of the list is `ASSUMED` equal to the middle (no wrap).

The Program Organize page (`bay_program/organize.rs`) is a dedicated screen: the PROGRAM dial moves the location pointer (item `organize.1.location`, 0..511), the soft buttons are **Swap**, **Move**, **Ok**, **Undo**. Swap or Move remembers the pointer as the source (pressing the same button again cancels), the dial then picks the destination, Ok runs the operation on the in-memory library (`UserLibrary`: stored programs plus the archive entries of the opened `.ns4b`, moved together as cells), Undo takes back the last operation or cancels a pending choice. Memory Protect blocks Ok and Undo with "Memory Protect is on", like a bank STORE. With a `.ns4b` open, program recall by location follows the archive headers (so moved programs recall from their new location) instead of the sorted catalog position. The Preset Organize page is section 5.3. Export backup ([cbin-and-presets.md](cbin-and-presets.md) section 5.5, `BackupLibraryState::export_backup`) writes the new layout; the current UI has no button for it, so the layout is not written out.

Live slots: `.ns4l` files load back into the eight Live slots (`LiveSlots::import_live_file`; **Load Live slots from the backup** in Settings, Library & Firmware (standalone and plugin, shown with a backup open, asks to confirm) loads the Live slots an opened backup holds; the other slots are kept, and the active slot is recalled when it was replaced).

### Engine-audible settings (`engine/settings.rs`)

`GlobalSettings` (defaults equal the pre-menu hard-coded values) is applied by `Stage4Engine::set_global_settings` (idempotent, no allocation).

| Setting | Effect | Status |
|---|---|---|
| Global Transpose +/-6 | added to the per-program transpose; held keys release at their start pitch | text `EMPIRICAL` (manual) |
| Fine Tune +/-50 ct | Organ wheels (`fine_tune_cents` + master), Piano voices started afterwards, Synth pitch | range `EMPIRICAL` (manual); mapping implemented, hardware cents unmeasured |
| Piano Pedal Noise / String Res +/-6 dB | linear gain on the pedal noise / sympathetic resonance | range `EMPIRICAL` (manual) |
| B3 Tonewheel Mode | crosstalk factor Clean 0, Vintage 1 1.0, Vintage 2 1.5 | factors `ASSUMED`; confirm with a hardware single-key spectrum |
| B3 Click Level | High = 2x click amplitude | `ASSUMED` |
| Rotary Bass/Horn | band gains `2 * share`, 50/50 = 1.0 | `ASSUMED` |
| Rotor/Horn speed, acceleration | firmware tables per choice (Low / Normal / High): horn 0.74 / 0.80 / 0.86 and 6.5 / 7.0 / 7.5 Hz, rotor 0.65 / 0.73 / 0.76 and 5.7 / 6.4 / 6.65 Hz, ramp step ratios 0.5 / 1 / 2 (`organ/rotary_laws.rs`, [leslie-settings](../research/leslie-settings.md)) | `VERIFIED` (ARM `0xC0112AC0`); base ramp times 0.7 s / 4.2 s `ASSUMED` |
| Mono output | both channels carry `(L+R)/2` | implemented |

Program Levels (`prog_level_db`) and per-program Transpose already existed. Not honoured: LED intensity (`UiOnly`). The MIDI, Extern, Output, trigger point and SW B items are in section 2b.

### 5.3 Preset Organize (Shift+Program 3, page 2, manual p.45)

The manual says the order of Programs and Presets can be rearranged with Swap and Move, "organizing presets works in just the same way". Page 2 of the Organize menu does that for the Preset Library of the opened `.ns4b`: `bay_program/organize_presets.rs`, items `organize.2.{location,section,swap,move,ok,undo}` (all `UiOnly`, `ASSUMED` except the manual-given verbs).

| Part | Behaviour | Status |
|---|---|---|
| Data | `PresetLibrary` keeps, per section (Organ, Piano, Synth), the archive entry at each flat location (`bank * 64 + position`). Read from the `.ns4o` / `.ns4n` / `.ns4y` headers at open (`nord_core::cbin::PresetIndex`). Cells are entry paths, or the virtual path of a preset stored with STORE (section 5.4) | header fields `VERIFIED` (`python tools/preset_slots.py "<backup>.ns4b"`: 544 presets, Organ 64 in bank 0, Piano 64 + 32 in banks 0-1, Synth 6 x 64 in banks 0-5, 0 duplicates, folder `Bank n+1` equals header bank + 1) |
| Capacity | Organ 2 banks, Piano 2, Synth 8 (128 / 128 / 512 locations) | `ASSUMED`: the factory banks are the folders `Bank 1..2`, `1..2`, `1..8` of the backup layout table; the manual gives no capacity |
| Section | Shift + PROGRAM dial steps Organ / Piano / Synth (no wrap); the location pointer is clamped into the new section and a pending choice is cancelled | `ASSUMED`: the manual does not say how the section is chosen |
| Location | PROGRAM dial moves the pointer; text `bank:position`, both 1-based, two digits (`1:05`, as the preset ids of manual p.42) | `ASSUMED` (open: the manual's example `1:27 B3 Flute 2` does not match the header location 8 of that preset in the factory backup, see OPEN-QUESTIONS) |
| Operations | Swap, Move, Ok, Undo, Memory Protect gate and messages as the Program page (section 5.2), one Undo level per section, `nord_core::library_ops` | manual text `EMPIRICAL`; ends of the list `ASSUMED` equal to the middle |
| Export | `plan_presets` (`library/export.rs`) compares each location with the archive index: an entry not at its old place is written with the new header bank / location (`PresetPut`, folder `Bank n+1`), an emptied location is removed (`preset_edits`); untouched entries stay byte-identical | tests `library/export_presets_tests.rs`, `cbin/backup_presets.rs` |

Storing a new preset and loading presets into the engine are section 5.4.

### 5.4 Preset Library: browse, load and store (manual p.41-42)

| Part | Behaviour | Status |
|---|---|---|
| Browse | ORGAN / PIANO / SYNTH in PRESET LIBRARY (Shift + PIANO / SYNTH: Single Layer) opens the browser; the PROGRAM dial walks the occupied locations of the section (`bay_program/preset_browse.rs`), the OLED lists their names and prints `bank:position name`. A backup without presets keeps the earlier model browser (Organ models, `.npno`, `.nsmp4`) | manual `EMPIRICAL`; the list order is the location (Num); Cat sort and Cancel (revert) are not built |
| Load | Every dial step requests the entry (`LoadRequest::Preset`); `library/preset_load.rs` decodes it and sends `ProgramEdit::LoadPreset` (undoable, [cbin-and-presets.md](cbin-and-presets.md) section 5.6); the panel controls follow; the sounds the preset names load like a program's. A load counts as a program edit (boxed `E`). Single Layer takes layer A of the file into the focused layer | engine rule `ASSUMED` for the layer choice, otherwise manual p.42-43 |
| Store | STORE, then ORGAN / PIANO / SYNTH: "Store Preset To" (`bay_program/preset_store.rs`); the dial, PAGE and BANK buttons and the Program buttons pick the location (starts on the loaded preset's cell, else the first free one), STORE confirms. A Preset Library button first and then STORE does the same; STORE AS names the preset first. Memory Protect blocks it like a program STORE ("Memory Protect is on"). The name defaults to the loaded preset's | flow `EMPIRICAL` (manual text); the screen text and the default name are `ASSUMED` |
| Data | A stored preset is a program snapshot plus the base entry (`bay_program/preset_user.rs`); its cell holds the virtual path `~user/<n>/<name>.<ext>`, so Preset Organize moves it and the browser lists it. Overwritten or organized-away presets are forgotten | |
| Export | Export backup writes each stored preset as a file at its location (`library/preset_export.rs`, `PresetPut`); other entries stay byte-identical (`library/export_presets_tests.rs`) | hardware acceptance open (OQ31) |

Not built: "Cancel" reverting to the previous sound, and sorting by Cat. The Synth sound and the effect chains of a stored preset follow the panel ([cbin-and-presets](cbin-and-presets.md) section 5.7; the fields left with the base are in OQ30).

---

## 6. MIDI learn (user bindings)

For generic controllers: a user binds any control to a physical one. Code: `nord_core::midi_learn`. No firmware equivalent: everything here is a design of this project.

| Item | Behaviour |
|---|---|
| Sources | CC (not 120..127), pitch bend, channel aftertouch, one Program Change number. Each on one channel or any |
| Target | A control id string (the host parameter id); the core does not interpret it |
| Range and invert | Position `p` is `0..1` (bend centre exactly 0.5); inverted `p' = 1 - p`; value `= min + p' * (max - min)` |
| Program Change | A button: each receipt flips between `min` and `max` (start at `min`, or `max` when inverted). The flip state restarts when the table is rebuilt |
| Cardinality | One binding per control; one source may drive several. At most 128 (`ASSUMED`) |
| Precedence | A message that matches a binding is not passed to the engine, so it overrides the firmware CC map (section 3). Bindings of unknown ids, and invalid ones from a hand-edited file, are ignored and the message keeps its firmware meaning |
| Learn | The first CC (not Bank Select 0 / 32, not Data Entry 6 / 38 or the NRPN / RPN selectors 98..101, not 120..127), pitch bend at least 1024 steps off centre, aftertouch at least 32, or Program Change. Thresholds `ASSUMED`. Notes never bind. The learned source carries its channel |
| Real time | `MidiMap` (editable, saved as JSON) compiles to `BindingTable`, a fixed-size `Copy` value: `apply` neither allocates nor locks |

### 6.1 Standalone (`nord-gui/src/midi_learn/`)

| Item | Behaviour |
|---|---|
| Where it runs | The MIDI input thread, before the engine. A binding sends the `AudioCommand` the on-screen control sends, so nothing changes on the audio thread |
| Screen | The UI moves the control on its next frame |
| Saved | `midi_map` in `modern_ui.json`, written on exit, restored at start-up. The plugin's writes keep it |
| Bindable controls | `master_level`, `organ_a/b_level`, `piano_a/b_level`, `synth_a/b/c_level`, `rotary_drive`, `rotary_speed_fast`, the drawbars of Organ A and B (`drawbar_*`, `drawbar_b_*`), and the seven layer switches (`*_enabled`). List: `midi_learn/targets.rs`; ids are host parameter ids |
| Drawbars and switches | A drawbar is `round(position * 8)`, fully out at the source's high end; it moves the physical position, which both layers share, and its own layer's stored preset unless that layer is in Drawbar Live. In the standalone the screen's live positions follow in both modes. A layer is on from position 0.5 |

### 6.2 List in Settings > MIDI (`modern_ui/midi_learn_panel.rs`, standalone and plugin)

One row per bindable control, under the headings Levels, Rotary, Organ A drawbars, Organ B drawbars and Layers: Learn (Cancel while waiting), what is bound (channels and programs from 1), Min and Max in percent, Invert, Any channel (off again means channel 1) and Clear; Clear all below. Closing Settings cancels a waiting Learn.

### 6.3 Plugin (`nord-plugin/src/midi_learn.rs`)

The list is the same, in the editor's Settings > MIDI. The audio thread cannot set a host parameter, so:

| Item | Behaviour |
|---|---|
| Where it runs | `process()`, before the native and LLE engines; a taken event reaches neither |
| Effect | The controller's position is used instead of the parameter from the next block, with the editor open or closed. After a program load it counts as a host move of that parameter |
| Back to the host | When the parameter moves (automation, a knob), or a program or preset loads. The editor's own write is not such a move, even when it arrives after a newer position |
| Open editor | Writes each position to the parameter once, one write at a time, so the host shows and can record it |
| Saved | The bindings, with the project (persist key `midi-learn`). Not the standalone's `modern_ui.json`. A position is not an edit of the project. It is in the saved project only once the editor wrote it to its parameter; one the editor never wrote is lost, and after a reopen the program's value plays |
| Learn | The audio thread takes one message and the editor binds it on its next frame |
| Real time | The table arrives through a bounded queue; positions are atomics |

Limits: a controller position is not saved with the project only if the editor never wrote it. An open editor writes every position it holds, including one moved while it was closed; with no editor open since the move, the position stays in memory only. A bound drawbar moves the stored preset only, so in Drawbar Live the plugin does not sound it.

Not yet built: right click on a control and the other controls (bean `ns4-mlrn`).
