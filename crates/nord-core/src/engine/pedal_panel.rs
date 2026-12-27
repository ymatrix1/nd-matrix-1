//! A "Panel Assigned" pedal that follows the lit panel functions (manual OS v1.6x p.60: "as
//! active on the panel"): Mst Clk Pedal Tap, Synth Vibrato in PED mode and a Pump in PED mode.
//!
//! ASSUMED, opt-in (`TripleState::panel_follows`, `--pedal-follows-panel`): no ARM run, the
//! harness has no pedal board (`docs/research/pedals-firmware.md` s7). Off, the pedal resolves to
//! the single `panel_assigned` target.

use super::pedal_assign::{PanelFunc, TripleFunc};
use super::Stage4Engine;
use crate::fx::Mod1Type;
use crate::synth::VibratoMode;

impl Stage4Engine {
    /// The functions a followed "Panel Assigned" pedal drives now. With nothing lit it is the
    /// `panel_assigned` target (Layer Scene II by default). No allocation.
    fn panel_funcs(&self) -> [Option<TripleFunc>; 3] {
        let tap = self.pedals.triple.panel_assigned == PanelFunc::MstClkTap;
        let vibrato = [&self.synth_a, &self.synth_b, &self.synth_c]
            .iter()
            .any(|s| s.vibrato_mode == VibratoMode::Pedal);
        let pump = self
            .fx_chains
            .iter()
            .any(|fx| fx.pump_ped_unit || (fx.mod1_ped && fx.mod1_type == Mod1Type::Pump));
        let lit = [
            tap.then_some(TripleFunc::MstClkTap),
            vibrato.then_some(TripleFunc::SynthVibrato),
            pump.then_some(TripleFunc::Pump),
        ];
        if lit.iter().any(Option::is_some) {
            return lit;
        }
        let target = match self.pedals.triple.panel_assigned {
            PanelFunc::LayerScene => TripleFunc::LayerSceneHold,
            PanelFunc::MstClkTap => TripleFunc::MstClkTap,
            PanelFunc::SynthVibrato => TripleFunc::SynthVibrato,
            PanelFunc::Pump => TripleFunc::Pump,
        };
        [Some(target), None, None]
    }

    /// Runs every followed function for one pedal event.
    pub(super) fn apply_panel_funcs(&mut self, value: u8, pressed: bool, released: bool) {
        for func in self.panel_funcs().into_iter().flatten() {
            self.apply_pedal_func(func, value, pressed, released);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{TriplePedal, TripleUnit};

    fn engine(follows: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        let t = &mut e.pedals.triple;
        t.panel_follows = follows;
        t.set_func(
            TripleUnit::Tp2,
            TriplePedal::Left,
            TripleFunc::PanelAssigned,
        );
        e
    }

    fn press(e: &mut Stage4Engine, value: u8) {
        e.triple_pedal(TripleUnit::Tp2, TriplePedal::Left, value);
    }

    #[test]
    fn vibrato_and_pump_in_ped_mode_are_followed_together() {
        let mut off = engine(false);
        off.synth_a.vibrato_mode = VibratoMode::Pedal;
        press(&mut off, 127);
        assert_eq!(off.synth_a.vibrato_ctrl, 0.0);
        assert!(off.scene.scene_2_active, "off: the single target");

        let mut e = engine(true);
        e.synth_a.vibrato_mode = VibratoMode::Pedal;
        e.fx_chains[2].mod1_type = Mod1Type::Pump;
        e.fx_chains[2].mod1_ped = true;
        press(&mut e, 127);
        assert_eq!(e.synth_a.vibrato_ctrl, 1.0);
        assert_eq!(e.pedals.pump_value(), 1.0);
        assert!(!e.scene.scene_2_active, "Layer Scene is not lit");
        press(&mut e, 0);
        assert_eq!(e.synth_a.vibrato_ctrl, 0.0);
    }

    #[test]
    fn pedal_tap_is_followed() {
        let mut e = engine(true);
        e.pedals.triple.panel_assigned = PanelFunc::MstClkTap;
        e.master_clock.bpm = 90.0;
        for _ in 0..4 {
            press(&mut e, 127);
            press(&mut e, 0);
            for _ in 0..24_000 {
                e.render_frame();
            }
        }
        assert!(
            (e.master_clock.bpm - 120.0).abs() < 0.5,
            "{}",
            e.master_clock.bpm
        );
        assert!(!e.scene.scene_2_active);
    }

    #[test]
    fn with_nothing_lit_it_is_the_layer_scene_pedal() {
        let mut e = engine(true);
        press(&mut e, 127);
        assert!(e.scene.scene_2_active);
        press(&mut e, 0);
        assert!(!e.scene.scene_2_active);
    }

    #[test]
    fn the_foot_switch_follows_too() {
        let mut e = engine(true);
        e.synth_c.vibrato_mode = VibratoMode::Pedal;
        e.pedals.foot_switch_b.func = TripleFunc::PanelAssigned;
        e.foot_switch_b(true);
        assert_eq!(e.synth_c.vibrato_ctrl, 1.0);
    }
}
