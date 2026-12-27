//! FX focus of the modern effects bay: which FX slot its tabs address.
//!
//! The bay's `state.fx_focus` has six values (`0` Org, `1` Pno, `2` Syn, `3` Glb, `4` Grp P,
//! `5` Grp S), while the classic panel's `fx_focus` is `0` Organ, `1` Piano, `2..=4` Synth A/B/C
//! (`panel::ui_state::fx::slot_for`). The bay must not pass its value as a slot: `Syn` (2) would
//! edit Piano B and `Glb` (3) Synth A.

use crate::audio::FX_SLOTS;
use crate::modern_ui::zones::Section;

/// FX slot (`0` Organ, `1..=2` Piano A/B, `3..=5` Synth A/B/C) the modern tab edits.
///
/// - `Org`, `Pno`, `Syn`: Organ, the Piano layer in focus (`piano_b`), the Synth layer in focus
///   (`synth_layer`, 0..=2 for A, B, C).
/// - `Glb`: Organ chain. ASSUMED: the manual has no "global" chain; GLOBAL (p.48) shares Delay,
///   Comp and Reverb from a source layer, and the tab's first slot is the natural source. Confirm
///   with the tab's intended behaviour.
/// - `Grp P` / `Grp S`: the first layer of the Piano / Synth section, where a GROUP edit starts.
pub fn modern_fx_slot(fx_focus: usize, piano_b: bool, synth_layer: u8) -> u8 {
    let piano = 1 + u8::from(piano_b);
    let slot = match fx_focus {
        1 | 4 => piano,
        2 | 5 => 3 + synth_layer.min(2),
        _ => 0,
    };
    slot.min(FX_SLOTS as u8 - 1)
}

/// The FX focus follows a layer button (manual p.48): the pressed layer becomes the one the
/// `Pno` / `Syn` tabs edit, and the bay shows its section. On `Glb`, `Grp P` and `Grp S` the tab
/// stays, because leaving it would end the GLOBAL or GROUP mode it stands for.
pub fn follow_layer(
    fx_focus: &mut usize,
    piano_b: &mut bool,
    synth_layer: &mut u8,
    (section, layer): (Section, usize),
) {
    let tab = match section {
        Section::Organ => 0,
        Section::Piano => {
            *piano_b = layer == 1;
            1
        }
        Section::Synth => {
            *synth_layer = layer.min(2) as u8;
            2
        }
    };
    if *fx_focus <= 2 {
        *fx_focus = tab;
    }
}

/// Press of a Piano FX chip: focus the Piano, and a second press steps to Layer B when it is
/// active (the classic `FxUi::focus_press`). Without an active Layer B the focus stays on A.
pub fn piano_fx_press(fx_focus: &mut usize, piano_b: &mut bool, b_active: bool) {
    if *fx_focus == 1 && b_active {
        *piano_b = !*piano_b;
    } else {
        *fx_focus = 1;
        *piano_b = *piano_b && b_active;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn piano_chip_steps_between_layers_only_when_b_is_active() {
        let (mut focus, mut b) = (0, false);
        super::piano_fx_press(&mut focus, &mut b, true);
        assert_eq!((focus, b), (1, false));
        super::piano_fx_press(&mut focus, &mut b, true);
        assert!(b, "second press steps to Layer B");
        assert_eq!(super::modern_fx_slot(focus, b, 0), 2);
        super::piano_fx_press(&mut focus, &mut b, false);
        assert!(!b, "B inactive: back on A");
    }

    use super::*;

    #[test]
    fn a_layer_press_moves_the_focus_but_keeps_a_mode_tab() {
        let (mut tab, mut b, mut syn) = (0, false, 0);
        follow_layer(&mut tab, &mut b, &mut syn, (Section::Piano, 1));
        assert_eq!((tab, b), (1, true));
        follow_layer(&mut tab, &mut b, &mut syn, (Section::Synth, 2));
        assert_eq!((tab, syn), (2, 2));
        follow_layer(&mut tab, &mut b, &mut syn, (Section::Organ, 1));
        assert_eq!(tab, 0, "both Organ layers share one chain");
        tab = 3;
        follow_layer(&mut tab, &mut b, &mut syn, (Section::Synth, 1));
        assert_eq!((tab, syn), (3, 1), "Glb stays, the layer is remembered");
    }

    #[test]
    fn tabs_address_the_slot_of_their_section() {
        assert_eq!(modern_fx_slot(0, false, 0), 0, "Org");
        assert_eq!(modern_fx_slot(1, false, 0), 1, "Pno = Piano A");
        assert_eq!(modern_fx_slot(1, true, 0), 2, "Pno with Layer B in focus");
        assert_eq!(modern_fx_slot(2, false, 0), 3, "Syn = Synth A, not Piano B");
        assert_eq!(modern_fx_slot(3, false, 0), 0, "Glb");
        assert_eq!(
            modern_fx_slot(4, true, 0),
            2,
            "Grp P follows the Piano layer"
        );
        assert_eq!(modern_fx_slot(5, false, 0), 3, "Grp S = first Synth layer");
        assert_eq!(modern_fx_slot(2, false, 2), 5, "Syn with Layer C in focus");
    }

    #[test]
    fn every_focus_value_is_a_valid_slot() {
        for f in 0..10 {
            for b in [false, true] {
                assert!((modern_fx_slot(f, b, 0) as usize) < FX_SLOTS);
            }
        }
    }
}
