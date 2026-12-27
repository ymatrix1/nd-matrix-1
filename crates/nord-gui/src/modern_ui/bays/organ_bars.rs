//! What each of the nine Organ drawbars shows for a model: its label, cap colour, whether it does
//! anything, and which LEDs of its ladder light (manual p.19 to p.21).

use nord_core::organ::OrganModel;

/// White caps in the B3 order; the other models keep the pattern.
const WHITE: [bool; 9] = [false, false, true, true, false, true, false, false, true];

/// Footages of the B3 bars, also used by the Pipe models (manual p.19, p.21).
const B3: [&str; 9] = ["16'", "5⅓'", "8'", "4'", "2⅔'", "2'", "1⅗'", "1⅓'", "1'"];

/// Vox bars: four footages, three mixtures, an unused bar and the tone mix.
///
/// VERIFIED: the footages each bar adds (bar 8 none, bar 9 the tone word) =
/// `vox_keys::DRAWBAR_SLOTS`, checked by `tools/arm_vox_slots.py`.
/// ASSUMED: the short names (`II`, `III`, `IV`, `Tone`) follow the usual Vox Continental print; a
/// panel photo would confirm them.
const VOX: [&str; 9] = ["16'", "8'", "4'", "2'", "II", "III", "IV", "-", "Tone"];

/// Farfisa voices in manual p.21 order (Bass 16, Strings 16, Flute 8, Oboe 8, Trumpet 8,
/// Strings 8, Flute 4, Strings 4, 2 2/3), shortened to the width of a bar.
///
/// ASSUMED: the abbreviations; the panel print would confirm them.
const FARFISA: [&str; 9] = [
    "BS16", "ST16", "FL8", "OB8", "TP8", "ST8", "FL4", "ST4", "2⅔",
];

/// Lowest position that switches a Farfisa register on.
///
/// VERIFIED: position 4 (`tools/arm_farfisa_tabs.py`, `docs/research/organ-farfisa-tab-law.md`).
const FARFISA_ON: u8 = 4;

/// One bar as the panel draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BarFace {
    pub label: &'static str,
    pub white: bool,
    /// `false` for the bar with no function on this model.
    pub used: bool,
}

pub(super) fn bar_face(model: OrganModel, index: usize) -> BarFace {
    let labels = match model {
        OrganModel::Vox => &VOX,
        OrganModel::Farfisa => &FARFISA,
        OrganModel::B3 | OrganModel::Pipe1 | OrganModel::Pipe2 => &B3,
    };
    BarFace {
        label: labels[index],
        white: WHITE[index],
        used: !(model == OrganModel::Vox && index == 7),
    }
}

/// LED mask of one ladder (bit 0 = the top LED) for a bar at `position`; dark in Drawbar Live.
/// Farfisa registers are switches: LEDs 5 to 8 while on, 1 to 4 while off (manual p.20).
pub(super) fn bar_leds(model: OrganModel, index: usize, live: bool, position: u8) -> u8 {
    if live || !bar_face(model, index).used {
        0
    } else if model == OrganModel::Farfisa {
        if position >= FARFISA_ON {
            0xF0
        } else {
            0x0F
        }
    } else {
        crate::modern_ui::ladders::first_leds(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(model: OrganModel) -> Vec<&'static str> {
        (0..9).map(|i| bar_face(model, i).label).collect()
    }

    #[test]
    fn each_family_has_its_own_names() {
        assert_eq!(labels(OrganModel::B3), B3);
        assert_eq!(labels(OrganModel::Pipe2), B3);
        assert_eq!(labels(OrganModel::Vox), VOX);
        assert_eq!(labels(OrganModel::Farfisa), FARFISA);
    }

    #[test]
    fn only_the_eighth_vox_bar_is_unused() {
        for model in [OrganModel::B3, OrganModel::Vox, OrganModel::Farfisa] {
            for i in 0..9 {
                let idle = model == OrganModel::Vox && i == 7;
                assert_eq!(bar_face(model, i).used, !idle);
            }
        }
        assert_eq!(bar_leds(OrganModel::Vox, 7, false, 8), 0);
    }

    #[test]
    fn farfisa_ladders_show_the_switch_and_live_is_dark() {
        assert_eq!(bar_leds(OrganModel::Farfisa, 0, false, 3), 0x0F);
        assert_eq!(bar_leds(OrganModel::Farfisa, 0, false, 4), 0xF0);
        assert_eq!(bar_leds(OrganModel::B3, 0, false, 3), 0b0000_0111);
        assert_eq!(bar_leds(OrganModel::B3, 0, false, 8), 0xFF);
        assert_eq!(bar_leds(OrganModel::Farfisa, 0, true, 8), 0);
    }
}
