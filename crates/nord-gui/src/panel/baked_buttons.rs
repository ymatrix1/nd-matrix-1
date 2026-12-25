//! Complete 1:1 button dispatch and real-time LED synchronization for the baked panel view.
//!
//! Wires all 97 buttons (including Organ/Piano/Synth `OCTAVE SHIFT` / `KB ZONE`, `SPLIT`,
//! `BANK/PAGE`, `STORE`, `LIVE MODE`, `SCENE II`, Piano Timbre/Acoustics/Unison/Touch/Comp,
//! Synth OSC/Arp/Voice/Vib/LFO/Filter/Amp/Unison, and all FX focus/on/model switches) to
//! `Stage4PanelState` and `AudioHandle`, and syncs the 197 panel LEDs (including the 3×4 green
//! `KB ZONE` LEDs and 10 keybed split LEDs) every frame.

use super::baked_sync::{self, edit_chain, fx_slot as fx_slot_of};
use super::kb_zone;
use super::organ_logic::step_octave;
use super::piano_logic;
use super::piano_models;
use super::prelude::*;
use super::ui_state::fx::{Choice, Tone, MOD2, REVERB};
use super::ui_state::Btn as SynthBtn;
use crate::audio::{FxEdit, FxFlag, OrganEdit, PianoEdit, SynthEdit, SynthParam, SynthTarget};
use crate::baked::{BakedButton, BakedPanelAssets};
use nord_core::fx::DelayFilterMode;
use nord_panel::behaviour::Trigger;

/// Organ, Piano, and Synth `KB ZONE` LED index quartets in `panel_layout.json`.
pub(crate) const ORGAN_KB_ZONE_LEDS: [usize; 4] = [16, 17, 18, 19];
pub(crate) const PIANO_KB_ZONE_LEDS: [usize; 4] = [37, 38, 39, 40];
pub(crate) const SYNTH_KB_ZONE_LEDS: [usize; 4] = [92, 93, 94, 95];
/// Split count LEDs (1/2/3 split points) in `bay-program`.
const SPLIT_COUNT_LEDS: [usize; 3] = [53, 54, 55];
/// 10 red split-point LEDs above the keybed (`y=413`).
const KEYBED_SPLIT_LEDS: [usize; 10] = [187, 188, 189, 190, 191, 192, 193, 194, 195, 196];
/// Program 1..=8 LED indices in `bay-program`.
const PROG_SLOT_LEDS: [usize; 8] = [68, 69, 70, 71, 72, 73, 74, 75];

/// Rotary speed and stop mode as one edit, which the plugin can map to host parameters.
fn send_rotary(state: &Stage4PanelState, audio: &AudioHandle) {
    audio.send_command(AudioCommand::Organ(OrganEdit::Rotary {
        fast: state.rotary_speed == RotarySpeed::Fast,
        stop_mode: state.rotary_stop,
    }));
}

/// Sets the vibrato / chorus type and ON of the Organ layer in focus (of both during SECTION
/// EDIT) and sends it, `Off` while its ON button is off.
fn edit_scanner(
    state: &mut Stage4PanelState,
    audio: &AudioHandle,
    edit: impl Fn((ScannerMode, bool)) -> (ScannerMode, bool),
) {
    for layer in state.edit_layers(state.organ_ui.focus_layer, 2) {
        let (mode, on) = edit(state.organ_vib_of(layer));
        state.set_organ_vib(layer, mode, on);
        audio.send_command(AudioCommand::Organ(OrganEdit::Scanner {
            layer: layer as u8,
            mode: if on { mode } else { ScannerMode::Off },
        }));
    }
}

fn send_synth_btn(state: &mut Stage4PanelState, audio: &AudioHandle, btn: SynthBtn, trig: Trigger) {
    state.synth_ui.press(btn, trig);
    for edit in state.synth_ui.take_edits() {
        audio.send_command(AudioCommand::Synth(edit));
    }
}

pub(super) fn send_program_action(
    state: &mut Stage4PanelState,
    audio: &AudioHandle,
    id: &str,
    trig: Trigger,
) {
    for cmd in state.edit_program(|p| p.activate(id, trig)) {
        audio.send_command(cmd);
    }
}

/// Menus on Shift + Program button 1 to 8 (manual p.44, `nord_panel` layout table).
const PROGRAM_MENUS: [&str; 8] = [
    "program.menu.system",
    "program.menu.sound",
    "program.menu.organize",
    "program.menu.aux_kb",
    "program.menu.output",
    "program.menu.pedal",
    "program.menu.midi",
    "program.menu.extern",
];

/// Optional hover tooltip for buttons whose Shift or secondary function isn't obvious from the cap.
pub(crate) fn button_tooltip(idx: usize, state: &Stage4PanelState) -> Option<String> {
    match idx {
        7 | 8 => Some(format!(
            "Organ OCTAVE SHIFT {:+} (click: octave, Shift+click: KB ZONE)",
            state.organ_octave_of(state.organ_ui.focus_layer)
        )),
        20 | 21 => Some(format!(
            "Piano OCTAVE SHIFT {:+} (click: octave, Shift+click: KB ZONE)",
            state.piano_ui.octave[state.piano_ui.layer()]
        )),
        60 | 61 => Some(format!(
            "Synth OCTAVE SHIFT {:+} (click: octave, Shift+click: KB ZONE)",
            state.synth_ui.layer().octave
        )),
        30 => Some(format!(
            "SPLIT {} (click to toggle keyboard split & KB ZONE LEDs)",
            if state.program_ui.split.on {
                "ON"
            } else {
                "OFF"
            }
        )),
        53 => Some(format!(
            "SHIFT {} (click: latch Shift for secondary functions, or leave the open screen)",
            if state.piano_ui.shift_latch {
                "LATCHED"
            } else {
                "OFF"
            }
        )),
        _ => None,
    }
}

/// Synchronize dynamic LEDs in `led_states` with `Stage4PanelState` so every LED matches the live
/// engine state (including after `.ns4p` preset loads, `SPLIT`, `OCTAVE SHIFT`, and `KB ZONE`).
pub(crate) fn sync_baked_leds(
    state: &Stage4PanelState,
    assets: &BakedPanelAssets,
    led_states: &mut [(bool, String)],
) {
    let set_by_id = |leds: &mut [(bool, String)], id: &str, on: bool| {
        if let Some(i) = assets
            .layout
            .leds
            .iter()
            .position(|l| l.id.as_deref() == Some(id))
        {
            leds[i].0 = on;
        }
    };

    baked_sync::sync_state_leds(state, &mut |id, on| set_by_id(led_states, id, on));

    // Section & layer activity LEDs
    set_by_id(led_states, "org-on", state.organ_section_on());
    set_by_id(led_states, "org-a", state.organ_a_active);
    set_by_id(led_states, "org-b", state.organ_b_active);
    set_by_id(
        led_states,
        "pno-on",
        state.piano_a_active || state.piano_b_active,
    );
    set_by_id(led_states, "pno-a", state.piano_a_active);
    set_by_id(led_states, "pno-b", state.piano_b_active);
    set_by_id(
        led_states,
        "syn-on",
        state.synth_a_active || state.synth_b_active || state.synth_c_active,
    );
    set_by_id(led_states, "syn-a", state.synth_a_active);
    set_by_id(led_states, "syn-b", state.synth_b_active);
    set_by_id(led_states, "syn-c", state.synth_c_active);

    // Program slots 1..=8 & mode LEDs
    let slot = usize::from(state.program_ui.loc.slot.min(7));
    for (i, &li) in PROG_SLOT_LEDS.iter().enumerate() {
        if li < led_states.len() {
            led_states[li].0 = i == slot;
        }
    }
    set_by_id(
        led_states,
        "live-led",
        state.program_ui.live.is_active() || state.program_ui.live_armed,
    );
    set_by_id(led_states, "scene2-led", state.program_ui.scene2);
    set_by_id(led_states, "transp-top-led", state.program_ui.transp.on);
    set_by_id(led_states, "m-whl", state.morph_wheel_active);
    set_by_id(led_states, "m-at", state.morph_at_active);
    set_by_id(led_states, "m-ped", state.morph_ctrl_active);

    // Split count LEDs (3 red dots above SPLIT)
    let split_leds = state.program_ui.split.leds();
    for (i, &li) in SPLIT_COUNT_LEDS.iter().enumerate() {
        if li < led_states.len() {
            led_states[li].0 = split_leds[i];
        }
    }

    // 10 red keybed split-point LEDs (C2..F6 across the 88-key bed)
    const SPLIT_ANCHORS: [u8; 10] = [36, 41, 48, 53, 60, 65, 72, 77, 84, 89];
    for (i, &li) in KEYBED_SPLIT_LEDS.iter().enumerate() {
        if li < led_states.len() {
            let mut lit = false;
            if state.program_ui.split.on {
                for sp in 0..3 {
                    if state.program_ui.split.enabled[sp] {
                        let note = state.program_ui.split.notes[sp];
                        let nearest = SPLIT_ANCHORS
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, &a)| a.abs_diff(note))
                            .map(|(idx, _)| idx);
                        if nearest == Some(i) {
                            lit = true;
                        }
                    }
                }
            }
            led_states[li].0 = lit;
        }
    }

    // Organ, Piano, Synth 4-LED green KB ZONE indicators
    let split_on = state.program_ui.split.on;
    let org_zone = kb_zone::shown(
        kb_zone::lits_of(state.organ_ui.kb_zone[state.organ_ui.focus_layer]),
        split_on,
    );
    for (i, &li) in ORGAN_KB_ZONE_LEDS.iter().enumerate() {
        if li < led_states.len() {
            led_states[li] = (org_zone[i], "green".to_string());
        }
    }
    let pno_zone = kb_zone::shown(
        kb_zone::lits(state.piano_ui.kb_zone[state.piano_ui.layer()]),
        split_on,
    );
    for (i, &li) in PIANO_KB_ZONE_LEDS.iter().enumerate() {
        if li < led_states.len() {
            led_states[li] = (pno_zone[i], "green".to_string());
        }
    }
    let syn_zone = kb_zone::shown(kb_zone::lits(state.synth_ui.layer().kb_zone), split_on);
    for (i, &li) in SYNTH_KB_ZONE_LEDS.iter().enumerate() {
        if li < led_states.len() {
            led_states[li] = (syn_zone[i], "green".to_string());
        }
    }
}

/// Dispatch a click on baked button `b` to `Stage4PanelState`, `AudioHandle`, and `led_states` /
/// `tri_states`.
pub(crate) fn handle_baked_button_click(
    b: &BakedButton,
    shift_key: bool,
    state: &mut Stage4PanelState,
    audio_handle: &AudioHandle,
    assets: &BakedPanelAssets,
    led_states: &mut [(bool, String)],
    tri_states: &mut [bool],
) {
    let shift = shift_key || state.piano_ui.shift_latch;
    let trig = if shift {
        Trigger::Shifted
    } else {
        Trigger::Primary
    };
    // The function printed below a button has its own id.
    let pick = |plain: &'static str, shifted: &'static str| if shift { shifted } else { plain };
    let find_led = |id: &str| {
        assets
            .layout
            .leds
            .iter()
            .position(|l| l.id.as_deref() == Some(id))
    };

    // 1. Index-based handlers for buttons without HTML data-* attributes (OCTAVE SHIFT, BANK, EXIT, etc.)
    match b.index {
        // Organ OCTAVE SHIFT - / + (Shift: KB ZONE - / +)
        7 | 8 => {
            let up = b.index == 8;
            let focus = state.organ_ui.focus_layer;
            if shift {
                let pos = kb_zone::position_of(state.organ_ui.kb_zone[focus]);
                let z = kb_zone::step(pos, up);
                for t in state.edit_layers(focus, 2) {
                    state.organ_ui.kb_zone[t] = kb_zone::leds(z);
                    audio_handle.send_command(AudioCommand::Organ(OrganEdit::Zone {
                        layer: t as u8,
                        leds: kb_zone::leds(z),
                    }));
                }
                state.piano_ui.shift_latch = false;
            } else {
                let v = step_octave(state.organ_octave_of(focus), up);
                for t in state.edit_layers(focus, 2) {
                    state.set_organ_octave(t, v);
                    audio_handle.send_command(AudioCommand::Organ(OrganEdit::Octave {
                        layer: t as u8,
                        shift: v,
                    }));
                }
                state
                    .program_ui
                    .popups
                    .show_octave(v, state.program_ui.now_ms);
            }
            return;
        }
        // Piano OCTAVE SHIFT - / + (Shift: KB ZONE - / +)
        20 | 21 => {
            let up = b.index == 21;
            let mut edits = Vec::new();
            if shift {
                piano_logic::zone_step(state, up, &mut edits);
                state.piano_ui.shift_latch = false;
            } else {
                piano_logic::octave_step(state, if up { 1 } else { -1 }, &mut edits);
                let v = state.piano_ui.octave[state.piano_ui.layer()];
                state
                    .program_ui
                    .popups
                    .show_octave(v, state.program_ui.now_ms);
            }
            for e in edits {
                audio_handle.send_command(AudioCommand::Piano(e));
            }
            return;
        }
        // Synth OCTAVE SHIFT - / + (Shift: KB ZONE - / +)
        60 | 61 => {
            let btn = if b.index == 60 {
                SynthBtn::OctaveDown
            } else {
                SynthBtn::OctaveUp
            };
            send_synth_btn(state, audio_handle, btn, trig);
            if shift {
                state.piano_ui.shift_latch = false;
            } else {
                let v = state.synth_ui.layer().octave;
                state
                    .program_ui
                    .popups
                    .show_octave(v, state.program_ui.now_ms);
            }
            return;
        }
        // Program: MST CLK tap
        31 => {
            let id = pick("mst_clk.tap_set", "mst_clk.pedal_tap");
            send_program_action(state, audio_handle, id, trig);
            state.piano_ui.shift_latch = false;
            return;
        }
        // Program: BANK / PAGE - and +
        34 | 35 => {
            let id = match (b.index == 35, shift) {
                (false, false) => "program.page_down",
                (true, false) => "program.page_up",
                (false, true) => "program.bank_down",
                (true, true) => "program.bank_up",
            };
            send_program_action(state, audio_handle, id, Trigger::Primary);
            state.piano_ui.shift_latch = false;
            return;
        }
        // Program: SOLO (Shift: UNDO)
        50 => {
            let id = pick("program.solo", "program.undo");
            send_program_action(state, audio_handle, id, trig);
            state.piano_ui.shift_latch = false;
            return;
        }
        // Program: PROG VIEW (Shift: PRESET NAME)
        49 => {
            let id = pick("program.prog_view", "program.preset_name");
            send_program_action(state, audio_handle, id, trig);
            state.piano_ui.shift_latch = false;
            return;
        }
        // Program: MON/COPY (Shift: PASTE)
        52 => {
            let id = if shift {
                "program.paste"
            } else {
                "program.mon_copy"
            };
            send_program_action(state, audio_handle, id, Trigger::Primary);
            state.piano_ui.shift_latch = false;
            return;
        }
        // Program: SHIFT / EXIT. A click leaves an open screen; without one it latches SHIFT.
        53 => {
            let open = state.program_ui.can_exit();
            if open {
                state.program_ui.exit();
            }
            state.piano_ui.shift_latch = !open && !state.piano_ui.shift_latch;
            return;
        }
        // Synth: ARP MENU / PATTERN
        65 => {
            send_synth_btn(state, audio_handle, SynthBtn::ArpMenu, trig);
            return;
        }
        // FX: VARIATION / GLOBAL
        82 => {
            edit_chain(state, audio_handle, |c| {
                c.mod1_variation = !shift && !c.mod1_variation;
            });
            return;
        }
        // FX: DELAY TAP / ANALOG
        90 => {
            edit_chain(state, audio_handle, |c| c.analog = !c.analog);
            return;
        }
        _ => {}
    }

    // 2. Toggle LED buttons
    if let Some(id) = b.toggle_led.as_deref() {
        if let Some(li) = find_led(id) {
            led_states[li].0 = !led_states[li].0;
            let on = led_states[li].0;
            let slot = fx_slot_of(state);
            match id {
                "org-on" => {
                    for (layer, changed) in state.organ_on_tap().into_iter().enumerate() {
                        if changed {
                            let active = [state.organ_a_active, state.organ_b_active][layer];
                            audio_handle.send_command(AudioCommand::SetLayerActive(layer, active));
                        }
                    }
                }
                "org-a" => {
                    state.organ_a_active = on;
                    state.organ_ui.focus_layer = 0;
                    audio_handle.send_command(AudioCommand::SetLayerActive(0, on));
                }
                "org-b" => {
                    state.organ_b_active = on;
                    state.organ_ui.focus_layer = 1;
                    audio_handle.send_command(AudioCommand::SetLayerActive(1, on));
                }
                "pno-on" => {
                    let mut edits = Vec::new();
                    let fx_focus = state.fx_focus;
                    piano_logic::on_tap(state, &mut edits);
                    // The FX FOCUS buttons choose the effects slot here.
                    state.fx_focus = fx_focus;
                    for e in edits {
                        audio_handle.send_command(AudioCommand::Piano(e));
                    }
                }
                "pno-a" => {
                    state.piano_a_active = on;
                    state.piano_ui.focus = 0;
                    audio_handle.send_command(AudioCommand::SetLayerActive(2, on));
                }
                "pno-b" => {
                    state.piano_b_active = on;
                    state.piano_ui.focus = 1;
                    audio_handle.send_command(AudioCommand::SetLayerActive(3, on));
                }
                "syn-on" => {
                    for (layer, on) in state.synth_on_tap() {
                        audio_handle.send_command(AudioCommand::SetLayerActive(4 + layer, on));
                    }
                }
                "syn-a" => {
                    state.synth_a_active = on;
                    state.synth_ui.focus_layer(0);
                    audio_handle.send_command(AudioCommand::SetLayerActive(4, on));
                }
                "syn-b" => {
                    state.synth_b_active = on;
                    state.synth_ui.focus_layer(1);
                    audio_handle.send_command(AudioCommand::SetLayerActive(5, on));
                }
                "syn-c" => {
                    state.synth_c_active = on;
                    state.synth_ui.focus_layer(2);
                    audio_handle.send_command(AudioCommand::SetLayerActive(6, on));
                }
                "m-whl" => state.morph_wheel_active = on,
                "m-at" => state.morph_at_active = on,
                "m-ped" => state.morph_ctrl_active = on,
                "rotary-organ" => {
                    state.organ_ui.rotary_organ = on;
                    audio_handle.send_command(AudioCommand::Organ(OrganEdit::RotaryOrgan(on)));
                }
                "rotary-stop" => {
                    state.rotary_stop = on;
                    send_rotary(state, audio_handle);
                }
                "org-vib-on" => {
                    edit_scanner(state, audio_handle, |(mode, _)| (mode, on));
                }
                "fx-master-on" => {
                    state.fx_ui.chains[usize::from(slot)].rack_on = on;
                    audio_handle.send_command(AudioCommand::Fx(FxEdit::Flag {
                        slot,
                        param: FxFlag::RackOn,
                        on,
                    }));
                }
                "perc-on" | "perc-soft" | "perc-fast" | "perc-third" => {
                    for layer in state.edit_layers(state.organ_ui.focus_layer, 2) {
                        let mut p = state.organ_perc_of(layer);
                        match id {
                            "perc-on" => p.on = on,
                            "perc-soft" => p.soft = on,
                            "perc-fast" => p.fast = on,
                            _ => p.third = on,
                        }
                        state.set_organ_perc(layer, p);
                        audio_handle.send_command(AudioCommand::Organ(OrganEdit::Percussion {
                            layer: layer as u8,
                            on: p.on,
                            soft: p.soft,
                            fast: p.fast,
                            third: p.third,
                        }));
                    }
                }
                "transp-top-led" => {
                    let id = pick("transp.on_set", "transp.panic");
                    send_program_action(state, audio_handle, id, trig);
                }
                "store-led" => {
                    let pid = if shift {
                        "program.store_as"
                    } else {
                        "program.store"
                    };
                    send_program_action(state, audio_handle, pid, Trigger::Primary);
                }
                "live-led" => {
                    let id = pick("program.live_mode", "program.num_pad");
                    send_program_action(state, audio_handle, id, trig);
                }
                "scene2-led" => {
                    send_program_action(state, audio_handle, "program.layer_scene_ii", trig);
                }
                "secedit-led" => {
                    let id = pick("program.section_edit", "program.layer_init");
                    // The mouse cannot hold the button while it turns a knob: a click latches it.
                    let latched = state.program_ui.section_latch.is_active();
                    let trig = if latched { trig } else { Trigger::Latch };
                    send_program_action(state, audio_handle, id, trig);
                }
                "plib-org" => {
                    send_program_action(state, audio_handle, "preset_library.organ", trig);
                }
                "plib-pno" => {
                    let id = pick("preset_library.piano", "preset_library.single_piano");
                    send_program_action(state, audio_handle, id, trig);
                }
                "plib-syn" => {
                    let id = pick("preset_library.synth", "preset_library.single_synth");
                    send_program_action(state, audio_handle, id, trig);
                }
                "kb-hold" => send_synth_btn(state, audio_handle, SynthBtn::KbHold, trig),
                "arp-run" => send_synth_btn(state, audio_handle, SynthBtn::ArpRun, trig),
                "arp-mode" => send_synth_btn(state, audio_handle, SynthBtn::ArpMode, trig),
                "syn-keep" => send_synth_btn(state, audio_handle, SynthBtn::Waveform, trig),
                "vib-menu" => send_synth_btn(state, audio_handle, SynthBtn::VibratoMenu, trig),
                "lfo-wf" => send_synth_btn(state, audio_handle, SynthBtn::LfoWaveform, trig),
                "osc-p" => send_synth_btn(state, audio_handle, SynthBtn::PitchSmp, trig),
                "osc-e" => send_synth_btn(state, audio_handle, SynthBtn::OscEnvelope, trig),
                "flt-t" => send_synth_btn(state, audio_handle, SynthBtn::FilterType, trig),
                "flt-e" => send_synth_btn(state, audio_handle, SynthBtn::FilterEnvelope, trig),
                "flt-on" => {
                    let layer = SynthTarget::Layer(state.synth_ui.focus.min(2) as u8);
                    audio_handle.send_command(AudioCommand::Synth(SynthEdit::Param(
                        layer,
                        SynthParam::FilterOn(on),
                    )));
                }
                "mod1-on" => edit_chain(state, audio_handle, |c| c.mod1_on = on),
                "mod2-on" => edit_chain(state, audio_handle, |c| c.mod2_on = on),
                "amp-on" => {
                    let amp = state.fx_ui.amp_switched(usize::from(slot), on);
                    edit_chain(state, audio_handle, |c| *c = amp);
                }
                "dly-on" => edit_chain(state, audio_handle, |c| c.delay_on = on),
                "comp-on" => edit_chain(state, audio_handle, |c| c.comp_on = on),
                "rev-on" => edit_chain(state, audio_handle, |c| c.reverb_on = on),
                _ => {}
            }
        }
    }

    // 3. Toggle pair buttons (`rotary-slow,rotary-fast`, `syn-mode-ana,syn-mode-smp`)
    if let Some(pair) = b.toggle_pair.as_deref() {
        let mut parts = pair.split(',');
        if let (Some(a_id), Some(b_id)) = (parts.next(), parts.next()) {
            if let (Some(ai), Some(bi)) = (find_led(a_id), find_led(b_id)) {
                let a_on = led_states[ai].0;
                led_states[ai].0 = !a_on;
                led_states[bi].0 = a_on;
                if a_id == "rotary-slow" {
                    state.rotary_speed = if !a_on {
                        RotarySpeed::Slow
                    } else {
                        RotarySpeed::Fast
                    };
                    // The speed button also releases STOP, which would keep both LEDs dark.
                    state.rotary_stop = false;
                    send_rotary(state, audio_handle);
                } else if a_id == "syn-mode-ana" || a_id == "syn-mode-smp" {
                    send_synth_btn(state, audio_handle, SynthBtn::Mode, trig);
                    if state.synth_ui.focus == 0 {
                        state.synth_osc_mode = state.synth_ui.layer().osc_mode();
                    }
                }
            }
        }
    }

    // 4. Cycle LEDs (`pno-t-brt,...`, `pno-softrel,...`, `v-mono,v-leg`, `vib-*`, `dly-fx*`, `rev-brt,rev-drk`)
    if let Some(cycle) = b.cycle_leds.as_deref() {
        let indices: Vec<usize> = cycle.split(',').filter_map(find_led).collect();
        if !indices.is_empty() {
            let cur = indices.iter().position(|&li| led_states[li].0);
            let mut next = cur.map_or(0, |c| c + 1);
            if next >= indices.len() {
                next = if b.allow_off { usize::MAX } else { 0 };
            }
            for (pos, &li) in indices.iter().enumerate() {
                led_states[li].0 = pos == next;
            }
            match cycle {
                "pno-t-brt,pno-t-mid,pno-t-sft" => {
                    state.piano_timbre = match next {
                        0 => PianoTimbre::Bright,
                        1 => PianoTimbre::Mid,
                        2 => PianoTimbre::Soft,
                        _ => PianoTimbre::Off,
                    };
                    audio_handle
                        .send_command(AudioCommand::Piano(PianoEdit::Timbre(state.piano_timbre)));
                }
                "pno-softrel,pno-strres,pno-pednoise" => {
                    let layer = state.piano_ui.layer() as u8;
                    let soft = next == 0;
                    state.piano_ui.soft_release[usize::from(layer)] = soft;
                    state.string_res = next == 1;
                    state.pedal_noise = next == 2;
                    audio_handle.send_command(AudioCommand::Piano(PianoEdit::SoftRelease {
                        layer,
                        on: soft,
                    }));
                    audio_handle.send_command(AudioCommand::SetPianoAcoustics {
                        string_res: state.string_res,
                        pedal_noise: state.pedal_noise,
                    });
                }
                "v-mono,v-leg" => send_synth_btn(state, audio_handle, SynthBtn::VoiceMode, trig),
                "vib-whl,vib-dly,vib-on" => {
                    send_synth_btn(state, audio_handle, SynthBtn::VibratoSel, trig);
                }
                "dly-fx1,dly-fx2,dly-fx3" => {
                    let fx = baked_sync::DELAY_FX_LEDS.get(next).copied().unwrap_or(0);
                    edit_chain(state, audio_handle, |c| c.delay_fx = fx);
                }
                "rev-brt,rev-drk" => {
                    let tone = match next {
                        0 => Tone::Bright,
                        1 => Tone::Dark,
                        _ => Tone::Normal,
                    };
                    edit_chain(state, audio_handle, |c| c.rev_tone = tone);
                }
                _ => {}
            }
        }
    }

    // 5. 2-LED 4-state cycles (`pno-uni`, `pno-touch`, `pno-comp`, `lfo-d`, `amp-v`, `syn-uni`, `dly-hp,dly-lp`)
    if let Some(c3) = b.cycle_3.as_deref() {
        let mut parts = c3.split(',');
        if let (Some(id1), Some(id2)) = (parts.next(), parts.next()) {
            if let (Some(i1), Some(i2)) = (find_led(id1), find_led(id2)) {
                let cur = match (led_states[i1].0, led_states[i2].0) {
                    (false, false) => 0,
                    (true, false) => 1,
                    (false, true) => 2,
                    (true, true) => 3,
                };
                let next = (cur + 1) % 4;
                led_states[i1].0 = next == 1 || next == 3;
                led_states[i2].0 = next == 2 || next == 3;
                let p_layer = state.piano_ui.layer() as u8;
                match c3 {
                    "pno-uni-1,pno-uni-2" => {
                        state.piano_ui.unison[usize::from(p_layer)] = next as u8;
                        audio_handle.send_command(AudioCommand::Piano(PianoEdit::Unison {
                            layer: p_layer,
                            amount: next as u8,
                        }));
                    }
                    "pno-touch-m,pno-touch-h" => {
                        // Three positions; `sync_state_leds` shows the new one.
                        let mut edits = Vec::new();
                        piano_logic::touch_cycle(state, &mut edits);
                        for e in edits {
                            audio_handle.send_command(AudioCommand::Piano(e));
                        }
                    }
                    "pno-comp-1,pno-comp-2" => {
                        state.piano_ui.dyn_comp[usize::from(p_layer)] = next as u8;
                        audio_handle.send_command(AudioCommand::Piano(PianoEdit::DynComp {
                            layer: p_layer,
                            amount: next as u8,
                        }));
                    }
                    "lfo-d1,lfo-d2" => {
                        send_synth_btn(state, audio_handle, SynthBtn::LfoDest, trig);
                    }
                    "amp-v1,amp-v2" => {
                        send_synth_btn(state, audio_handle, SynthBtn::AmpEnvelope, trig);
                    }
                    "syn-uni-1,syn-uni-2" => {
                        send_synth_btn(state, audio_handle, SynthBtn::Unison, trig);
                    }
                    "dly-hp,dly-lp" => {
                        let mode = match next {
                            1 => DelayFilterMode::Hp,
                            2 => DelayFilterMode::Lp,
                            3 => DelayFilterMode::Bp,
                            _ => DelayFilterMode::Off,
                        };
                        edit_chain(state, audio_handle, |c| c.delay_filter = mode);
                    }
                    _ => {}
                }
            }
        }
    }

    // 6. Program 1..=8 buttons
    if let Some(p_num) = b.prog_btn {
        let n = p_num.clamp(1, 8);
        if shift {
            send_program_action(state, audio_handle, PROGRAM_MENUS[n - 1], trig);
            state.piano_ui.shift_latch = false;
        } else {
            for cmd in state.edit_program(|p| p.program_button(n as u8)) {
                audio_handle.send_command(cmd);
            }
        }
    }

    // 7. SPLIT button (activates real split routing + lights split LEDs & KB ZONE LEDs)
    if b.split_btn {
        let id = pick("split.on_set", "split.set_key");
        send_program_action(state, audio_handle, id, trig);
        state.piano_ui.shift_latch = false;
    }

    // 8. FX FOCUS buttons (Organ / Piano / Synth)
    if let Some(target) = b.fx_focus.as_deref() {
        state.fx_focus = match target {
            "organ" => 0,
            "piano" => 1,
            _ => 2,
        };
        let groups: [(&str, &str, &[&str], &str); 3] = [
            (
                "organ",
                "org-fx-focus",
                &["fxf-org-a", "fxf-org-b"],
                "accent",
            ),
            (
                "piano",
                "pno-fx-focus",
                &["fxf-pno-a", "fxf-pno-b"],
                "green",
            ),
            (
                "synth",
                "syn-fx-focus",
                &["fxf-syn-a", "fxf-syn-b", "fxf-syn-c"],
                "amber",
            ),
        ];
        for (name, hdr, strip, col) in groups {
            let active = name == target;
            if let Some(hi) = find_led(hdr) {
                led_states[hi] = (active, col.to_string());
            }
            for &sid in strip {
                if let Some(si) = find_led(sid) {
                    led_states[si] = (active, col.to_string());
                }
            }
        }
    }

    // 9. Selector buttons: the next value of the lit column
    if let Some(group) = b.cycle_btn.as_deref() {
        let next = baked_sync::lit_index(assets, tri_states, group).map_or(0, |c| (c + 1) % 6);
        pick_selector(group, next, state, audio_handle, assets, tri_states);
    }
}

fn index_in<T: Copy + PartialEq>(table: &[Choice<T>], kind: T) -> Option<usize> {
    table.iter().position(|c| c.engine == Some(kind))
}

/// Chooses value `next` of the selector `group_name` (its triangle or printed name was clicked, or
/// its button stepped there).
pub(crate) fn pick_selector(
    group_name: &str,
    next: usize,
    state: &mut Stage4PanelState,
    audio_handle: &AudioHandle,
    assets: &BakedPanelAssets,
    tri_states: &mut [bool],
) {
    for (on, t) in tri_states.iter_mut().zip(&assets.layout.tris) {
        if t.group == group_name {
            *on = t.tri_idx == next;
        }
    }
    match group_name {
        "org-model" => {
            let models = baked_sync::ORGAN;
            let model = models[next % models.len()];
            let b3_bass = next == baked_sync::B3_BASS;
            for layer in state.edit_layers(state.organ_ui.focus_layer, 2) {
                state.set_organ_model(layer, model, b3_bass);
                audio_handle.send_command(AudioCommand::Organ(OrganEdit::LayerModel {
                    layer: layer as u8,
                    model,
                    b3_bass,
                }));
            }
        }
        "org-vib" => {
            let modes = baked_sync::VIB;
            let mode = modes[next % modes.len()];
            edit_scanner(state, audio_handle, |(_, on)| (mode, on));
        }
        "pno-cat" => {
            let cats = baked_sync::PIANO;
            state.piano_cat = cats[next % cats.len()];
            audio_handle.send_command(AudioCommand::Piano(PianoEdit::Category(state.piano_cat)));
            // With a sound bank open this also loads a piano of that type.
            piano_models::load_type(state);
        }
        "fx-mod1" => {
            let kind = baked_sync::MOD1[next % 6];
            edit_chain(state, audio_handle, |c| c.pick_mod1(kind));
        }
        "fx-mod2" => {
            let kind = baked_sync::MOD2[next % 6];
            edit_chain(state, audio_handle, |c| {
                c.mod2_on = true;
                c.mod2_sel = index_in(&MOD2, kind).unwrap_or(c.mod2_sel);
            });
        }
        "fx-amp" => {
            let cabinet = baked_sync::AMP[next % 6];
            edit_chain(state, audio_handle, |c| {
                c.amp_on = true;
                c.cabinet = cabinet;
            });
        }
        "fx-rev" => {
            let model = baked_sync::REVERB[next % 6];
            edit_chain(state, audio_handle, |c| {
                c.reverb_on = true;
                c.rev_sel = index_in(&REVERB, model).unwrap_or(c.rev_sel);
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn octave_shift_and_kb_zone_buttons_and_leds_work_for_all_three_sections() {
        let ctx = egui::Context::default();
        let assets = BakedPanelAssets::get_or_load(&ctx);
        let mut state = Stage4PanelState::default();
        let (audio, rx) = AudioHandle::new();
        let mut leds: Vec<(bool, String)> = assets
            .layout
            .leds
            .iter()
            .map(|l| (l.on, l.color.clone()))
            .collect();
        let mut tris: Vec<bool> = assets.layout.tris.iter().map(|t| t.on).collect();

        // Turn SPLIT on first so KB ZONE LEDs illuminate
        handle_baked_button_click(
            &assets.layout.buttons[30],
            false,
            &mut state,
            &audio,
            &assets,
            &mut leds,
            &mut tris,
        );
        assert!(state.program_ui.split.on, "SPLIT button must enable split");
        sync_baked_leds(&state, &assets, &mut leds);
        assert!(
            ORGAN_KB_ZONE_LEDS.iter().all(|&i| leds[i].0),
            "all 4 Organ KB ZONE LEDs must light when split is on (default all-zones)"
        );

        // Organ OCTAVE UP (btn 8), Piano OCTAVE DOWN (btn 20), Synth OCTAVE UP (btn 61)
        handle_baked_button_click(
            &assets.layout.buttons[8],
            false,
            &mut state,
            &audio,
            &assets,
            &mut leds,
            &mut tris,
        );
        assert_eq!(state.organ_octave_of(0), 1);

        handle_baked_button_click(
            &assets.layout.buttons[20],
            false,
            &mut state,
            &audio,
            &assets,
            &mut leds,
            &mut tris,
        );
        assert_eq!(state.piano_ui.octave[0], -1);

        handle_baked_button_click(
            &assets.layout.buttons[61],
            false,
            &mut state,
            &audio,
            &assets,
            &mut leds,
            &mut tris,
        );
        assert_eq!(state.synth_ui.layer().octave, 1);

        // Shift+OCTAVE UP steps KB ZONE from all-zones (0b1111) to zone 1 (0b0001)
        handle_baked_button_click(
            &assets.layout.buttons[8],
            true,
            &mut state,
            &audio,
            &assets,
            &mut leds,
            &mut tris,
        );
        sync_baked_leds(&state, &assets, &mut leds);
        assert_eq!(
            [
                leds[ORGAN_KB_ZONE_LEDS[0]].0,
                leds[ORGAN_KB_ZONE_LEDS[1]].0,
                leds[ORGAN_KB_ZONE_LEDS[2]].0,
                leds[ORGAN_KB_ZONE_LEDS[3]].0,
            ],
            [true, false, false, false],
            "Shift+Organ OCTAVE+ must light only KB ZONE LED 1"
        );

        let cmds: Vec<_> = rx.try_iter().collect();
        assert!(cmds.len() >= 5, "expected real AudioCommands, got {cmds:?}");
    }

    /// A panel with its lamps, for tests that click buttons by the LED they toggle.
    struct Rig {
        assets: BakedPanelAssets,
        state: Stage4PanelState,
        audio: AudioHandle,
        rx: crossbeam_channel::Receiver<AudioCommand>,
        engine: nord_core::engine::Stage4Engine,
        leds: Vec<(bool, String)>,
        tris: Vec<bool>,
    }

    impl Rig {
        fn new() -> Self {
            let assets = BakedPanelAssets::get_or_load(&egui::Context::default());
            let (audio, rx) = AudioHandle::new();
            let leds = assets.layout.leds.iter();
            let mut rig = Self {
                leds: leds.map(|l| (l.on, l.color.clone())).collect(),
                tris: vec![false; assets.layout.tris.len()],
                state: Stage4PanelState::default(),
                engine: nord_core::engine::Stage4Engine::new(48_000.0),
                assets,
                audio,
                rx,
            };
            rig.sync();
            rig
        }

        fn sync(&mut self) {
            for cmd in self.rx.try_iter() {
                crate::audio::apply_audio_command(cmd, &mut self.engine, &mut 0.85);
            }
            sync_baked_leds(&self.state, &self.assets, &mut self.leds);
            baked_sync::sync_tris(&self.state, &self.assets, &mut self.tris);
        }

        fn toggle(&mut self, led: &str) {
            let buttons = &self.assets.layout.buttons;
            let b = buttons
                .iter()
                .find(|b| b.toggle_led.as_deref() == Some(led))
                .unwrap()
                .clone();
            handle_baked_button_click(
                &b,
                false,
                &mut self.state,
                &self.audio,
                &self.assets,
                &mut self.leds,
                &mut self.tris,
            );
            self.sync();
        }

        fn pick(&mut self, group: &str, i: usize) {
            let (s, t) = (&mut self.state, &mut self.tris);
            pick_selector(group, i, s, &self.audio, &self.assets, t);
            self.sync();
        }

        fn lit(&self, id: &str) -> bool {
            let mut leds = self.assets.layout.leds.iter();
            self.leds[leds.position(|l| l.id.as_deref() == Some(id)).unwrap()].0
        }
    }

    #[test]
    fn effects_edits_leave_the_other_layers_alone() {
        let mut r = Rig::new();
        let piano = nord_core::fx::Mod1Type::Wah;
        r.state.fx_focus = 1;
        r.pick("fx-mod1", 4);
        r.toggle("dly-on");
        let before = r.state.fx_ui.chains.clone();
        assert_eq!(r.engine.fx_chains[2].mod1_type, piano);

        r.state.fx_focus = 0;
        r.pick("fx-mod1", 1);
        r.pick("fx-mod2", 3);
        r.pick("fx-amp", 2);
        r.pick("fx-rev", 5);
        for idx in 17..=30 {
            let (s, a) = (&mut r.state, &r.audio);
            super::super::baked_view::apply_baked_knob(idx, 0.9, 0.0, false, s, a);
        }
        r.sync();
        assert_eq!(r.state.fx_ui.chains[1..], before[1..]);
        let fx = &r.engine.fx_chains;
        assert_eq!(fx[2].mod1_type, piano);
        assert!(fx[2].delay_enabled && !fx[0].delay_enabled);
        assert_eq!(fx[0].mod1_type, nord_core::fx::Mod1Type::Tremolo);
        assert!((fx[0].reverb_mix - 0.9).abs() < 1e-6);
        assert!((fx[4].reverb_mix - 0.9).abs() > 0.1, "Synth A");
    }

    #[test]
    fn effects_lamps_follow_the_chain_in_focus() {
        let mut r = Rig::new();
        r.pick("fx-amp", 1);
        r.toggle("comp-on");
        assert!(r.lit("amp-on") && r.lit("comp-on"));
        r.state.fx_focus = 1;
        r.sync();
        assert!(!r.lit("amp-on") && !r.lit("comp-on"));
        assert_eq!(baked_sync::lit_index(&r.assets, &r.tris, "fx-amp"), None);
        // The first click acts on the Piano's own value, not on the lamp of the Organ.
        r.toggle("comp-on");
        assert!(r.lit("comp-on") && r.engine.fx_chains[2].comp_enabled);
    }

    /// The host has no Amp ON parameter, so after OFF the read-back clears model, drive and EQ.
    #[test]
    fn amp_on_brings_back_what_off_took_away() {
        for host in [false, true] {
            let mut r = Rig::new();
            r.pick("fx-amp", 2);
            super::super::baked_view::apply_baked_knob(21, 0.6, 0.0, false, &mut r.state, &r.audio);
            r.sync();
            let on = r.engine.fx_chains[0].amp_cabinet;
            r.toggle("amp-on");
            assert_eq!(r.engine.fx_chains[0].drive_amount, 0.0);
            if host {
                let c = &mut r.state.fx_ui.chains[0];
                (c.cabinet, c.drive) = (nord_core::fx::AmpCabinet::Off, 0.0);
                r.sync();
            }
            assert_eq!(baked_sync::lit_index(&r.assets, &r.tris, "fx-amp"), Some(2));
            r.toggle("amp-on");
            let fx = &r.engine.fx_chains[0];
            assert_eq!((fx.amp_cabinet, fx.drive_amount), (on, 0.6), "host {host}");
        }
    }

    /// The per-layer host values win over the global ones, so the global commands did nothing.
    #[test]
    fn piano_type_and_timbre_go_out_as_edits_of_both_layers() {
        let mut r = Rig::new();
        let (s, t) = (&mut r.state, &mut r.tris);
        pick_selector("pno-cat", 1, s, &r.audio, &r.assets, t);
        let timbre = r
            .assets
            .layout
            .buttons
            .iter()
            .find(|b| b.cycle_leds.as_deref() == Some("pno-t-brt,pno-t-mid,pno-t-sft"));
        let timbre = timbre.unwrap().clone();
        for _ in 0..4 {
            let (s, l) = (&mut r.state, &mut r.leds);
            handle_baked_button_click(&timbre, false, s, &r.audio, &r.assets, l, &mut r.tris);
        }
        let sent: Vec<_> = r.rx.try_iter().collect();
        assert!(matches!(
            sent[0],
            AudioCommand::Piano(PianoEdit::Category(PianoCategory::Upright))
        ));
        assert!(matches!(
            sent.last(),
            Some(AudioCommand::Piano(PianoEdit::Timbre(PianoTimbre::Off)))
        ));
    }

    #[test]
    fn clicking_a_printed_name_chooses_that_value() {
        let assets = BakedPanelAssets::get_or_load(&egui::Context::default());
        let mut s = Stage4PanelState::default();
        let (audio, rx) = AudioHandle::new();
        let mut tris = vec![false; assets.layout.tris.len()];
        pick_selector("org-model", 1, &mut s, &audio, &assets, &mut tris);
        assert_eq!(s.organ_model, OrganModel::Vox);
        assert_eq!(rx.try_iter().count(), 1);
        s.piano_ui.models = vec!["a.npno".into(), "b.npno".into()];
        s.piano_ui.model_types = vec![PianoCategory::Grand, PianoCategory::Clav];
        pick_selector("pno-cat", 3, &mut s, &audio, &assets, &mut tris);
        assert_eq!(s.piano_cat, PianoCategory::Clav);
        assert_eq!(s.piano_ui.model_request.as_deref(), Some("b.npno"));
    }

    #[test]
    fn all_97_baked_buttons_dispatch_safely_against_live_engine() {
        let ctx = egui::Context::default();
        let assets = BakedPanelAssets::get_or_load(&ctx);
        assert_eq!(assets.layout.buttons.len(), 97);

        for b in &assets.layout.buttons {
            let mut state = Stage4PanelState::default();
            let (audio, rx) = AudioHandle::new();
            let mut leds: Vec<(bool, String)> = assets
                .layout
                .leds
                .iter()
                .map(|l| (l.on, l.color.clone()))
                .collect();
            let mut tris: Vec<bool> = assets.layout.tris.iter().map(|t| t.on).collect();

            handle_baked_button_click(b, false, &mut state, &audio, &assets, &mut leds, &mut tris);
            sync_baked_leds(&state, &assets, &mut leds);

            let mut engine = nord_core::engine::Stage4Engine::new(48_000.0);
            let mut vol = 0.85;
            for cmd in rx.try_iter() {
                crate::audio::apply_audio_command(cmd, &mut engine, &mut vol);
            }
            let mut l = [0.0_f32; 32];
            let mut r = [0.0_f32; 32];
            engine.process_block(&mut l, &mut r);
            assert!(
                l.iter().chain(r.iter()).all(|s| s.is_finite()),
                "button {} produced non-finite audio",
                b.index
            );
        }
    }

    /// A panel to click on.
    struct Panel {
        assets: BakedPanelAssets,
        state: Stage4PanelState,
        audio: AudioHandle,
        rx: crossbeam_channel::Receiver<AudioCommand>,
        leds: Vec<(bool, String)>,
        tris: Vec<bool>,
    }

    impl Panel {
        fn new() -> Self {
            let assets = BakedPanelAssets::get_or_load(&egui::Context::default());
            let (audio, rx) = AudioHandle::new();
            Self {
                leds: assets
                    .layout
                    .leds
                    .iter()
                    .map(|l| (l.on, l.color.clone()))
                    .collect(),
                tris: assets.layout.tris.iter().map(|t| t.on).collect(),
                state: Stage4PanelState::default(),
                assets,
                audio,
                rx,
            }
        }

        /// Clicks the button that `is` finds and returns the commands it sent.
        fn click(&mut self, shift: bool, is: impl Fn(&BakedButton) -> bool) -> Vec<AudioCommand> {
            let b = self.assets.layout.buttons.iter().find(|b| is(b)).unwrap();
            sync_baked_leds(&self.state, &self.assets, &mut self.leds);
            handle_baked_button_click(
                b,
                shift,
                &mut self.state,
                &self.audio,
                &self.assets,
                &mut self.leds,
                &mut self.tris,
            );
            sync_baked_leds(&self.state, &self.assets, &mut self.leds);
            self.rx.try_iter().collect()
        }

        fn led(&mut self, shift: bool, id: &str) -> Vec<AudioCommand> {
            self.click(shift, |b| b.toggle_led.as_deref() == Some(id))
        }
    }

    #[test]
    fn program_buttons_follow_page_live_store_and_shift() {
        use crate::panel::bay_program::model::Screen;
        let mut p = Panel::new();
        p.click(false, |b| b.index == 35); // PAGE +
        p.click(false, |b| b.prog_btn == Some(3));
        assert_eq!(p.state.program_ui.loc.label(), "A:23");
        assert_eq!(p.state.prog_id, "A:23");

        p.led(false, "store-led");
        p.click(false, |b| b.prog_btn == Some(5));
        let target = p.state.program_ui.store.bank_target().unwrap();
        assert_eq!(target.label(), "A:25");
        assert_eq!(p.state.program_ui.loc.label(), "A:23", "nothing was loaded");
        p.click(false, |b| b.index == 53); // EXIT
        assert!(!p.state.piano_ui.shift_latch);

        p.led(false, "live-led");
        p.click(false, |b| b.prog_btn == Some(2));
        assert_eq!(p.state.program_ui.live.slot(), Some(1));

        p.click(false, |b| b.index == 53); // SHIFT
        p.click(false, |b| b.prog_btn == Some(1));
        assert!(matches!(p.state.program_ui.screen, Screen::Menu(_)));
        p.click(false, |b| b.index == 53); // EXIT
        assert_eq!(p.state.program_ui.screen, Screen::Home);

        let view = p.state.program_ui.view;
        p.click(false, |b| b.index == 49); // PROG VIEW
        assert_ne!(p.state.program_ui.view, view);
        p.click(true, |b| b.index == 50); // UNDO
        assert_eq!(p.state.program_ui.screen, Screen::Undo);
    }

    #[test]
    fn a_user_preset_keeps_its_name_until_a_program_is_chosen() {
        let mut p = Panel::new();
        (p.state.prog_id, p.state.prog_title) = ("U:01".into(), "Mine".into());
        p.state.begin_program_frame(1);
        p.click(false, |b| b.split_btn);
        assert_eq!(p.state.prog_id, "U:01");
        assert_eq!(p.state.program_ui.title, "Mine");
        p.click(false, |b| b.prog_btn == Some(4));
        assert_eq!(p.state.prog_id, "A:14");
    }

    #[test]
    fn preset_library_buttons_open_their_browser() {
        use crate::panel::bay_program::model::{PresetKind, Screen};
        for (id, kind) in [
            ("plib-org", PresetKind::Organ),
            ("plib-pno", PresetKind::Piano),
            ("plib-syn", PresetKind::Synth),
        ] {
            let mut p = Panel::new();
            p.led(false, id);
            let single = false;
            assert_eq!(p.state.program_ui.screen, Screen::Preset { kind, single });
            let lit = |p: &Panel| {
                let layout = &p.assets.layout.leds;
                p.leds[layout
                    .iter()
                    .position(|l| l.id.as_deref() == Some(id))
                    .unwrap()]
                .0
            };
            assert!(lit(&p), "{id}");
            p.click(false, |b| b.index == 53); // EXIT
            assert!(!lit(&p), "{id}");
        }
    }

    #[test]
    fn organ_controls_edit_the_layer_in_focus() {
        let mut p = Panel::new();
        let a = (p.state.organ_perc_of(0), p.state.organ_vib_of(0));
        let model_a = p.state.organ_model_of(0);
        p.state.organ_ui.focus_layer = 1;
        let sent = [p.led(false, "perc-on"), p.led(false, "org-vib-on")].concat();
        assert!(sent.iter().all(|c| matches!(
            c,
            AudioCommand::Organ(
                OrganEdit::Percussion { layer: 1, .. } | OrganEdit::Scanner { layer: 1, .. }
            )
        )));
        assert_eq!(sent.len(), 2);
        let Panel {
            assets,
            state,
            audio,
            tris,
            ..
        } = &mut p;
        pick_selector("org-model", 1, state, audio, assets, tris);
        assert_eq!(state.organ_model_of(1).0, OrganModel::Vox);
        assert_eq!((state.organ_perc_of(0), state.organ_vib_of(0)), a);
        assert_eq!(state.organ_model_of(0), model_a);
        let lit = |p: &mut Panel| {
            sync_baked_leds(&p.state, &p.assets, &mut p.leds);
            let leds = &p.assets.layout.leds;
            let i = leds.iter().position(|l| l.id.as_deref() == Some("perc-on"));
            p.leds[i.unwrap()].0
        };
        assert_eq!(lit(&mut p), p.state.organ_ui.perc_b.on);
        p.state.organ_ui.focus_layer = 0;
        assert_eq!(lit(&mut p), a.0.on);
    }

    #[test]
    fn section_on_brings_back_the_layers_that_were_on() {
        let mut p = Panel::new();
        p.state.piano_a_active = true;
        p.state.piano_b_active = false;
        (p.state.synth_a_active, p.state.synth_b_active) = (true, false);
        p.state.synth_c_active = false;
        for id in ["pno-on", "pno-on", "syn-on", "syn-on"] {
            p.led(false, id);
        }
        assert!(p.state.piano_a_active && !p.state.piano_b_active);
        assert!(p.state.synth_a_active);
        assert!(!p.state.synth_b_active && !p.state.synth_c_active);
    }

    #[test]
    fn kb_touch_has_three_positions() {
        let mut p = Panel::new();
        let first = p.state.piano_touch;
        let mut seen = Vec::new();
        for _ in 0..3 {
            p.click(false, |b| {
                b.cycle_3.as_deref() == Some("pno-touch-m,pno-touch-h")
            });
            assert!(!seen.contains(&p.state.piano_touch));
            seen.push(p.state.piano_touch);
        }
        assert_eq!(seen.last(), Some(&first));
    }

    #[test]
    fn the_mode_button_of_synth_b_leaves_synth_a_alone() {
        let mut p = Panel::new();
        let a = p.state.synth_osc_mode;
        p.state.synth_ui.focus_layer(1);
        let sent = p.click(false, |b| {
            b.toggle_pair
                .as_deref()
                .is_some_and(|t| t.contains("syn-mode-ana"))
        });
        assert!(!sent.is_empty());
        assert!(sent.iter().all(|c| matches!(
            c,
            AudioCommand::Synth(SynthEdit::Param(SynthTarget::Layer(1), _))
        )));
        assert_eq!(p.state.synth_osc_mode, a);
    }
}
