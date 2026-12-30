//! The engine's per-program menu settings, read from the shadow engine for the menus to follow.

use nord_core::engine::{AuxVelocityCurve, ExternDevices, ExternLayer, Stage4Engine};

/// Per Program buses, Extern and Aux KB as the engine holds them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineMenus {
    pub buses: [u8; 7],
    pub extern_layers: [ExternLayer; 3],
    pub extern_velocity: [AuxVelocityCurve; 3],
    pub extern_devices: [ExternDevices; 3],
    pub aux_enabled: bool,
    pub aux_curve: AuxVelocityCurve,
}

impl EngineMenus {
    pub fn of(engine: &Stage4Engine) -> Self {
        Self {
            buses: engine.output_routing.bus,
            extern_layers: engine.extern_out.layers,
            extern_velocity: engine.extern_menu.velocity,
            extern_devices: engine.extern_menu.devices,
            aux_enabled: engine.aux_kb.enabled,
            aux_curve: engine.aux_kb.curve,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_reads_each_setting() {
        let mut e = Stage4Engine::new(48_000.0);
        e.output_routing.bus = [1; 7];
        e.aux_kb.enabled = true;
        e.extern_out.layers[1].program = 9;
        let got = EngineMenus::of(&e);
        assert_eq!((got.buses, got.aux_enabled), ([1; 7], true));
        assert_eq!(got.extern_layers[1].program, 9);
    }
}
