//! PIANO SELECT as pure state: the library models grouped by piano type (manual p.24-25).
//!
//! TYPE picks one of the six types and selects a model of it; the dial steps through the models
//! of the current type; the TYPE LEDs follow the type of the current model. With no library (or a
//! flat list without types) TYPE only changes the engine type, which still drives the timbre sets.

use super::state::Stage4PanelState;

/// The loaded Piano A model changed to model `i`: move the dial there and light the LED of its
/// type (the engine type is sent by the library when the sound arrives).
pub fn follow_loaded(s: &mut Stage4PanelState, i: usize) {
    let u = &mut s.piano_ui;
    u.model_idx = i;
    if let Some(&c) = u.model_types.get(i) {
        u.last_model[c.index()] = Some(i);
        s.piano_cat = c;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::piano::PianoCategory;

    #[test]
    fn a_loaded_model_moves_the_dial_and_the_type() {
        let mut s = Stage4PanelState::default();
        s.piano_ui.model_types = vec![PianoCategory::Grand, PianoCategory::Clav];
        follow_loaded(&mut s, 1);
        assert_eq!(s.piano_ui.model_idx, 1);
        assert_eq!(s.piano_cat, PianoCategory::Clav);
        assert_eq!(s.piano_ui.last_model[PianoCategory::Clav.index()], Some(1));
    }
}
