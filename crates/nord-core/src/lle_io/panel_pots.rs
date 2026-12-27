//! The host firmware's own table of panel pots (knobs, faders, drawbars): the control ids of
//! [`PanelEvent::Analog`](super::PanelEvent::Analog). Note:
//! `docs/research/panel-analog-inputs.md` s7.

/// First `Analog` id of the pots: pot `n` is `ANALOG_BASE + n`.
/// ASSUMED: the offset is a choice of this port that keeps the ids apart from other id spaces.
pub const ANALOG_BASE: u16 = 0x8000;

/// Pot names, indexed by the firmware's logical input, which is also the id of the event the
/// firmware posts when the pot moves (tag `0xC053F9C8`).
/// EMPIRICAL (OS v1.66, `tools/arm_panel_controls.py check`): the event id of all 43 inputs; the
/// name of 1 to 14 and 16 to 42 by the popup title or, for the drawbars 6 to 14, by the 8 LED bar
/// that follows the pot. 0 (Master Level) by its DSP word (`tests/panel_analog_fw.rs`). The
/// names are the labels of the service image's control table. Input 15 has no entry there and
/// no visible effect: it is left unnamed.
pub const POT_NAMES: [&str; 43] = [
    "Master Level",
    "Rotary Drive",
    "Level Organ A",
    "Level Organ B",
    "Level Piano A",
    "Level Piano B",
    "Drawbar 1",
    "Drawbar 2",
    "Drawbar 3",
    "Drawbar 4",
    "Drawbar 5",
    "Drawbar 6",
    "Drawbar 7",
    "Drawbar 8",
    "Drawbar 9",
    "",
    "Level Synth A",
    "Level Synth B",
    "Level Synth C",
    "Osc Ctrl",
    "LFO Rate",
    "Osc Env Amount",
    "Arp Rate",
    "Glide",
    "Filter Frequency",
    "Filter Env Amount",
    "Filter Resonance",
    "LFO Amount",
    "Mod2 Amount",
    "Mod1 Rate",
    "EQ Drive",
    "Mod1 Amount",
    "EQ Frequency",
    "Arp Range",
    "Mod2 Rate",
    "EQ Treble",
    "EQ Bass",
    "EQ Mid",
    "Delay Rate",
    "Delay Mix",
    "Reverb Amount",
    "Comp Amount",
    "Delay Feedback",
];

/// `Analog` id of the pot named `name`.
pub fn pot_id(name: &str) -> Option<u16> {
    let n = POT_NAMES.iter().position(|p| !p.is_empty() && *p == name)?;
    u16::try_from(n).ok().map(|n| ANALOG_BASE + n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_follow_the_firmware_input_order() {
        assert_eq!(pot_id("Master Level"), Some(0x8000));
        assert_eq!(pot_id("Drawbar 1"), Some(0x8006));
        assert_eq!(pot_id("Filter Frequency"), Some(0x8018));
        assert_eq!(pot_id("Delay Feedback"), Some(0x802A));
        assert_eq!(pot_id(""), None, "input 15 has no name");
        assert_eq!(pot_id("Pitch Stick"), None, "not a panel pot");
        let mut names: Vec<_> = POT_NAMES.iter().filter(|n| !n.is_empty()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 42, "names are unique");
    }
}
