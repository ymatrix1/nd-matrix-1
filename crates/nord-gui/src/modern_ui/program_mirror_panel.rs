//! Shows the settings a program stores for the menus and the Synth Extern row: the Per Program
//! buses (manual p.59), Extern (p.46-47, p.63-64) and Aux KB (p.57-58). The engine already has
//! them (`apply_program`); nothing is sent from here.

use crate::audio::control::EngineMenus;
use crate::panel::Stage4PanelState;
use nord_core::cbin::ProgramDecoded;
use nord_core::engine::AuxVelocityCurve;
use nord_panel::menus::{all_items, Value};

/// The Output menu's Per Program items, in `ProgramBuses` order.
pub(super) const BUS_ITEMS: [&str; 7] = [
    "output.3.organ_bus",
    "output.3.rotary_bus",
    "output.4.piano_a_bus",
    "output.4.piano_b_bus",
    "output.5.synth_a_bus",
    "output.5.synth_b_bus",
    "output.5.synth_c_bus",
];

/// The menu values of the program, by item id. Items the program does not decide are left out.
fn menu_values(prog: &ProgramDecoded) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    if let Some(buses) = prog.global.audio_bus {
        for (i, (id, value)) in BUS_ITEMS.into_iter().zip(buses.0).enumerate() {
            // The Rotary (the second source) has two special stored values, both the menu's Auto.
            let value = usize::from(value);
            let value = if i == 1 { value.min(4) } else { value };
            out.push((id.to_string(), Value::Index(value)));
        }
    }
    for (p, layer) in prog
        .global
        .extern_layers
        .iter()
        .flatten()
        .zip(["a", "b", "c"])
    {
        let mut put = |name: &str, value| out.push((format!("extern.{name}_{layer}"), value));
        put("2.velocity", Value::Index(usize::from(p.velocity.min(2))));
        put("3.bank_msb", Value::Int(i32::from(p.bank_msb.min(128)) - 1));
        put("4.bank_lsb", Value::Int(i32::from(p.bank_lsb.min(128)) - 1));
        put("5.program", Value::Int(i32::from(p.program)));
        for (name, stored) in ["6.cc1", "7.cc2"].into_iter().zip(p.cc_number) {
            // a stored 0 keeps the current number, as in the engine
            if stored > 0 {
                put(name, Value::Int(i32::from(stored.min(120)) - 1));
            }
        }
        put("8.mod_wheel", Value::Bool(p.mod_wheel));
        put("9.aftertouch", Value::Bool(p.aftertouch));
        put("10.control_pedal", Value::Bool(p.control_pedal));
        put("11.swell_pedal", Value::Bool(p.swell_pedal));
        put("12.volume_pedal", Value::Bool(p.volume_pedal));
        put("13.send_on_load", Value::Bool(p.send_on_load));
    }
    if let Some(panel) = prog.global.panel {
        let on = Value::Bool(panel.aux_kb_enabled);
        out.push(("aux_kb.1.enable".to_string(), on));
        let curve = Value::Index(usize::from(panel.aux_kb_curve.min(2)));
        out.push(("aux_kb.3.curve".to_string(), curve));
    }
    out
}

fn velocity_index(c: AuxVelocityCurve) -> usize {
    match c {
        AuxVelocityCurve::Soft => 0,
        AuxVelocityCurve::Medium => 1,
        AuxVelocityCurve::Hard => 2,
    }
}

/// Shows the settings the engine holds (see `ModernUiState::follow_engine_menus`).
pub(super) fn show_engine_menus(state: &mut Stage4PanelState, engine: &EngineMenus) {
    let mut values: Vec<(String, Value)> = Vec::new();
    for (i, (id, value)) in BUS_ITEMS.into_iter().zip(engine.buses).enumerate() {
        let value = usize::from(value);
        // the Rotary is the second source
        let value = if i == 1 { value.min(4) } else { value };
        values.push((id.to_string(), Value::Index(value)));
    }
    let bank = |v: Option<u8>| Value::Int(v.map_or(-1, i32::from));
    for (i, layer) in ["a", "b", "c"].into_iter().enumerate() {
        let l = engine.extern_layers[i];
        let d = engine.extern_devices[i];
        let velocity = Value::Index(velocity_index(engine.extern_velocity[i]));
        for (name, value) in [
            ("2.velocity", velocity),
            ("3.bank_msb", bank(l.bank_msb)),
            ("4.bank_lsb", bank(l.bank_lsb)),
            ("5.program", Value::Int(i32::from(l.program))),
            ("6.cc1", Value::Int(i32::from(l.cc_numbers[0]))),
            ("7.cc2", Value::Int(i32::from(l.cc_numbers[1]))),
            ("8.mod_wheel", Value::Bool(d.mod_wheel)),
            ("9.aftertouch", Value::Bool(d.aftertouch)),
            ("10.control_pedal", Value::Bool(d.control_pedal)),
            ("11.swell_pedal", Value::Bool(d.swell_pedal)),
            ("12.volume_pedal", Value::Bool(d.volume_pedal)),
            ("13.send_on_load", Value::Bool(l.send_on_load)),
        ] {
            values.push((format!("extern.{name}_{layer}"), value));
        }
        let ui = &mut state.synth_ui.layers[i];
        ui.extern_on = l.enabled;
        ui.extern_vals = [l.cc_values[0], l.cc_values[1], l.program];
    }
    let enabled = Value::Bool(engine.aux_enabled);
    values.push(("aux_kb.1.enable".to_string(), enabled));
    let curve = Value::Index(velocity_index(engine.aux_curve));
    values.push(("aux_kb.3.curve".to_string(), curve));
    show(state, values);
}

fn show(state: &mut Stage4PanelState, values: Vec<(String, Value)>) {
    let items = all_items();
    for (id, value) in values {
        if let Some((_, item)) = items.iter().find(|(_, item)| item.id == id) {
            state.program_ui.menu.show(item.id, value);
        }
    }
}

/// Shows `prog`'s menu values and the Extern chip and dials of each Synth layer.
pub(super) fn mirror_stored_menus(state: &mut Stage4PanelState, prog: &ProgramDecoded) {
    let mut prog = prog.clone();
    if !state.program_extern {
        prog.global.extern_layers = None;
        prog.global.panel = None;
    }
    let prog = &prog;
    show(state, menu_values(prog));
    let stored = prog.global.extern_layers.iter().flatten();
    for (layer, p) in state.synth_ui.layers.iter_mut().zip(stored) {
        layer.extern_on = p.enabled;
        layer.extern_vals = [p.cc_value[0], p.cc_value[1], p.program];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::ModernUiState;
    use nord_core::cbin::audio_routing::ProgramBuses;
    use nord_core::cbin::program_extern::ExternProgram;

    fn shown(state: &Stage4PanelState, id: &str) -> Value {
        let items = all_items();
        let (_, item) = items.iter().find(|(_, item)| item.id == id).unwrap();
        state.program_ui.menu.value(item)
    }

    #[test]
    fn a_program_load_shows_its_stored_menus() {
        let mut prog = ProgramDecoded::default();
        prog.global.audio_bus = Some(ProgramBuses([1, 5, 2, 0, 3, 4, 4]));
        let mut layers = [ExternProgram::default(); 3];
        layers[1] = ExternProgram {
            enabled: true,
            bank_msb: 3,
            cc_number: [8, 3],
            cc_value: [10, 20],
            program: 30,
            ..ExternProgram::default()
        };
        prog.global.extern_layers = Some(layers);
        prog.global.panel.as_mut().unwrap().aux_kb_enabled = true;
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        state.apply_program(&prog);
        modern.sync_program(&mut state);
        let buses: Vec<Value> = BUS_ITEMS.iter().map(|id| shown(&state, id)).collect();
        assert_eq!(buses, [1, 4, 2, 0, 3, 4, 4].map(Value::Index));
        assert_eq!(shown(&state, "extern.3.bank_msb_b"), Value::Int(2));
        assert_eq!(shown(&state, "extern.6.cc1_b"), Value::Int(7));
        assert_eq!(shown(&state, "extern.3.bank_msb_a"), Value::Int(-1));
        assert_eq!(shown(&state, "aux_kb.1.enable"), Value::Bool(true));
        assert!(state.synth_ui.layers[1].extern_on);
        assert!(!state.synth_ui.layers[0].extern_on);
        assert_eq!(state.synth_ui.layers[1].extern_vals, [10, 20, 30]);
        assert!(!state.program_ui.menu.chosen("output.3.organ_bus"));
    }

    #[test]
    fn the_menus_follow_the_engine_without_a_load() {
        let mut engine = nord_core::engine::Stage4Engine::new(48_000.0);
        engine.output_routing.bus = [2, 4, 0, 4, 0, 4, 4];
        engine.extern_out.layers[2].enabled = true;
        engine.extern_out.layers[2].program = 11;
        engine.aux_kb.enabled = true;
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let view = EngineMenus::of(&engine);
        modern.follow_engine_menus(&mut state, Some(view));
        assert_eq!(shown(&state, "output.3.organ_bus"), Value::Index(2));
        assert_eq!(shown(&state, "extern.5.program_c"), Value::Int(11));
        assert_eq!(shown(&state, "aux_kb.1.enable"), Value::Bool(true));
        assert!(state.synth_ui.layers[2].extern_on);
        // an unchanged engine leaves a later menu value alone
        let item = nord_panel::menus::find_item("output.3.organ_bus").unwrap();
        state.program_ui.menu.set(item.id, Value::Index(3));
        modern.follow_engine_menus(&mut state, Some(view));
        modern.follow_engine_menus(&mut state, None);
        assert_eq!(shown(&state, "output.3.organ_bus"), Value::Index(3));
    }

    #[test]
    fn every_item_the_mirror_writes_exists() {
        let items = all_items();
        for (id, _) in menu_values(&ProgramDecoded::default()) {
            assert!(items.iter().any(|(_, item)| item.id == id), "{id}");
        }
    }
}
