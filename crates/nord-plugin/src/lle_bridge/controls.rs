//! Host parameters that are a physical pot of the keyboard, as the firmware's control table
//! names them ([`nord_core::lle_io::panel_pots`]). A parameter with no pot of its own (per layer
//! or per effect chain values behind one focused knob, switches, menu entries) is not forwarded.

use nord_core::lle_io::panel_pots::pot_id;

/// One watched parameter: the pot it moves and the direction of its sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HostControl {
    pub id: u16,
    inverted: bool,
}

impl HostControl {
    /// Pot travel (`0.0..=1.0`) of the parameter's normalised value.
    pub(super) fn travel(self, normalized: f32) -> f32 {
        if self.inverted {
            1.0 - normalized
        } else {
            normalized
        }
    }
}

/// `(host parameter id, firmware pot name)`. VERIFIED: the pot names and ids (see
/// [`nord_core::lle_io::panel_pots`], `tools/arm_panel_controls.py check`;
/// `every_entry_is_a_host_parameter_with_a_pot`). ASSUMED: that the parameter's normalised value is the pot
/// travel (`synth_filter_cutoff` and `synth_filter_resonance` use the plugin's own tapers, not
/// compared with the firmware's); that the organ drawbars are layer A's (the pots edit the
/// focused layer, and the plugin sends no focus).
const POTS: [(&str, &str); 20] = [
    ("master_level", "Master Level"),
    ("rotary_drive", "Rotary Drive"),
    ("organ_a_level", "Level Organ A"),
    ("organ_b_level", "Level Organ B"),
    ("piano_a_level", "Level Piano A"),
    ("piano_b_level", "Level Piano B"),
    ("drawbar_1_16", "Drawbar 1"),
    ("drawbar_2_5_1_3", "Drawbar 2"),
    ("drawbar_3_8", "Drawbar 3"),
    ("drawbar_4_4", "Drawbar 4"),
    ("drawbar_5_2_2_3", "Drawbar 5"),
    ("drawbar_6_2", "Drawbar 6"),
    ("drawbar_7_1_3_5", "Drawbar 7"),
    ("drawbar_8_1_1_3", "Drawbar 8"),
    ("drawbar_9_1", "Drawbar 9"),
    ("synth_a_level", "Level Synth A"),
    ("synth_b_level", "Level Synth B"),
    ("synth_c_level", "Level Synth C"),
    ("synth_filter_cutoff", "Filter Frequency"),
    ("synth_filter_resonance", "Filter Resonance"),
];

/// The pot behind host parameter `param`, if any.
pub(super) fn host_control(param: &str) -> Option<HostControl> {
    let name = POTS.iter().find(|p| p.0 == param)?.1;
    Some(HostControl {
        id: pot_id(name)?,
        // EMPIRICAL (`tools/arm_panel_controls.py check`): a drawbar's sample 0 lights all 8 LEDs
        // of its bar (position 8) and 255 none.
        inverted: name.starts_with("Drawbar "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Stage4Params;
    use nih_plug::prelude::Params;
    use nord_core::lle_io::translate::unit_to_u16;

    #[test]
    fn every_entry_is_a_host_parameter_with_a_pot() {
        let ids: Vec<String> = Stage4Params::default()
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        for (param, _) in POTS {
            assert!(ids.iter().any(|i| i == param), "{param}");
            assert!(host_control(param).is_some(), "{param}");
        }
        assert_eq!(host_control("master_bpm"), None);
    }

    #[test]
    fn a_drawbar_position_is_the_sample_that_lights_that_many_leds() {
        let c = host_control("drawbar_1_16").unwrap();
        assert_eq!(c.id, 0x8006);
        // the samples `arm_panel_controls.py check` writes for positions 0..=8
        let raws: Vec<u16> = (0..=8u8)
            .map(|k| unit_to_u16(c.travel(f32::from(k) / 8.0)) >> 8)
            .collect();
        assert_eq!(raws, [255, 223, 191, 159, 128, 96, 64, 32, 0]);
        let level = host_control("organ_a_level").unwrap();
        assert_eq!(level.travel(0.25), 0.25);
    }
}
