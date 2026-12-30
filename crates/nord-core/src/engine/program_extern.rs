//! Applies the Extern and Aux KB settings a program stores (manual p.57-58, p.63-64: both are
//! saved with the program).
//!
//! Spec: `docs/specs/midi-and-control.md` section 2a.
//!
//! Provenance of the value maps: the stored ranges and defaults are the firmware edit table's
//! (`VERIFIED`, `cbin::program_extern`, checked by
//! `tests::a_loaded_program_sets_extern_and_aux_kb`); the menu coding `stored - 1` of the CC
//! numbers and bank words is `EMPIRICAL`: the stored range is one larger than the menu's and the
//! stored default is the menu default plus one.

use super::*;
use crate::cbin::program_extern::ExternProgram;
use crate::cbin::program_panel::PanelProgram;

/// Highest CC number the menu offers.
const CC_MAX: u8 = 119;

pub(super) fn curve(stored: u8) -> AuxVelocityCurve {
    match stored {
        0 => AuxVelocityCurve::Soft,
        1 => AuxVelocityCurve::Medium,
        _ => AuxVelocityCurve::Hard,
    }
}

/// The CC number of a stored value; `None` for the stored 0, which keeps the current number (the
/// engine has no "Off" number).
pub(super) fn cc_number(stored: u8) -> Option<u8> {
    stored.checked_sub(1).map(|n| n.min(CC_MAX))
}

/// The Bank Select value of a stored word; `None` is "--" (not sent).
pub(super) fn bank(stored: u8) -> Option<u8> {
    stored.checked_sub(1).map(|n| n.min(127))
}

impl Stage4Engine {
    /// Switches the program Extern and Aux KB settings on or off. Hosts apply their options
    /// after a load, so turning it off also switches off the Extern layers and the Aux KB the
    /// loaded program switched on. Turning it on affects the next load. Allocation free.
    pub fn set_program_extern(&mut self, on: bool) {
        if !std::mem::replace(&mut self.program_extern, on) || on {
            return;
        }
        for (i, enabled) in std::mem::take(&mut self.program_switched_on.0)
            .into_iter()
            .enumerate()
        {
            if enabled {
                self.set_layer_extern(i, false);
            }
        }
        if std::mem::take(&mut self.program_switched_on.1) {
            self.aux_kb.enabled = false;
        }
    }

    /// The loaded program's Extern layers; `None` leaves them.
    pub(super) fn apply_program_extern(&mut self, stored: Option<[ExternProgram; 3]>) {
        let Some(stored) = stored.filter(|_| self.program_extern) else {
            return;
        };
        for (i, p) in stored.into_iter().enumerate() {
            self.program_switched_on.0[i] = p.enabled;
            if self.extern_out.layers[i].enabled != p.enabled {
                self.set_layer_extern(i, p.enabled);
            }
            self.extern_menu.velocity[i] = curve(p.velocity);
            self.extern_menu.devices[i] = ExternDevices {
                mod_wheel: p.mod_wheel,
                aftertouch: p.aftertouch,
                control_pedal: p.control_pedal,
                swell_pedal: p.swell_pedal,
                volume_pedal: p.volume_pedal,
            };
            let layer = &mut self.extern_out.layers[i];
            for (number, stored) in layer.cc_numbers.iter_mut().zip(p.cc_number) {
                *number = cc_number(stored).unwrap_or(*number);
            }
            layer.cc_values = p.cc_value;
            layer.bank_msb = bank(p.bank_msb);
            layer.bank_lsb = bank(p.bank_lsb);
            layer.program = p.program;
            layer.send_on_load = p.send_on_load;
        }
    }

    /// The loaded program's Aux KB switch and curve; `None` leaves them. The layers the Aux KB
    /// plays are not decoded.
    pub(super) fn apply_program_panel(&mut self, stored: Option<PanelProgram>) {
        if let Some(p) = stored.filter(|_| self.program_extern) {
            self.program_switched_on.1 = p.aux_kb_enabled;
            self.aux_kb.enabled = p.aux_kb_enabled;
            self.aux_kb.curve = curve(p.aux_kb_curve);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::handoff::StateMask;
    use super::*;
    use crate::cbin::ProgramDecoded;

    #[test]
    fn a_loaded_program_sets_extern_and_aux_kb() {
        let mut prog = ProgramDecoded::default();
        let mut layers = [ExternProgram::default(); 3];
        layers[1] = ExternProgram {
            enabled: true,
            velocity: 2,
            aftertouch: false,
            cc_number: [12, 0],
            bank_msb: 5,
            program: 42,
            cc_value: [7, 9],
            send_on_load: false,
            ..ExternProgram::default()
        };
        prog.global.extern_layers = Some(layers);
        prog.global.panel = Some(PanelProgram {
            aux_kb_enabled: true,
            aux_kb_curve: 0,
            ..PanelProgram::default()
        });
        let mut e = Stage4Engine::new(48_000.0);
        e.extern_out.layers[0].enabled = true;
        e.apply_program(&prog);
        let [a, b, _] = &e.extern_out.layers;
        assert!(!a.enabled && b.enabled);
        assert_eq!(a.cc_numbers, [2, 2], "the stored default is the menu's 2");
        assert_eq!((b.cc_numbers, b.cc_values), ([11, 2], [7, 9]));
        assert_eq!((b.bank_msb, b.bank_lsb, b.program), (Some(4), None, 42));
        assert_eq!(e.extern_menu.velocity[1], AuxVelocityCurve::Hard);
        assert!(!e.extern_menu.devices[1].aftertouch);
        assert!(e.aux_kb.enabled);
        assert_eq!(e.aux_kb.curve, AuxVelocityCurve::Soft);

        // A captured (Live) state brings them back.
        let state = e.capture_state();
        e.apply_program(&ProgramDecoded::default());
        assert!(!e.extern_out.layers[1].enabled && !e.aux_kb.enabled);
        e.apply_state(state);
        assert!(e.extern_out.layers[1].enabled && e.aux_kb.enabled);
        assert_eq!(e.extern_out.layers[1].program, 42);
    }

    /// Recall, Undo, Redo and Paste reach the audio engine through `swap_state`.
    #[test]
    fn a_swap_of_the_program_exchanges_extern_and_aux_kb() {
        let mut e = Stage4Engine::new(48_000.0);
        e.set_layer_extern(1, true);
        e.extern_out.layers[1].program = 42;
        e.aux_kb.enabled = true;
        let mut state = e.capture_state();
        e.set_layer_extern(1, false);
        e.extern_out.layers[1].program = 0;
        e.aux_kb.enabled = false;
        e.swap_state(&mut state, StateMask::ALL);
        assert!(e.extern_out.layers[1].enabled && e.aux_kb.enabled);
        assert_eq!(e.extern_out.layers[1].program, 42);
        e.swap_state(&mut state, StateMask::ALL);
        assert!(!e.extern_out.layers[1].enabled && !e.aux_kb.enabled);
    }

    #[test]
    fn the_legacy_switch_keeps_the_panel_settings_before_or_after_a_load() {
        let mut prog = ProgramDecoded::default();
        prog.global.extern_layers.as_mut().unwrap()[0].enabled = true;
        prog.global.panel.as_mut().unwrap().aux_kb_enabled = true;
        let mut e = Stage4Engine::new(48_000.0);
        e.set_program_extern(false);
        e.apply_program(&prog);
        assert!(!e.extern_out.layers[0].enabled && !e.aux_kb.enabled);
        // a host that applies its options after the load
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&prog);
        e.set_program_extern(false);
        assert!(!e.extern_out.layers[0].enabled && !e.aux_kb.enabled);
    }

    #[test]
    fn a_program_without_the_fields_leaves_the_settings() {
        let mut prog = ProgramDecoded::default();
        prog.global.extern_layers = None;
        prog.global.panel = None;
        let mut e = Stage4Engine::new(48_000.0);
        e.extern_out.layers[2].enabled = true;
        e.aux_kb.enabled = true;
        e.apply_program(&prog);
        assert!(e.extern_out.layers[2].enabled && e.aux_kb.enabled);
    }
}
