//! Section logic of the Synth on the classic panel, like `organ_logic.rs`.

use super::prelude::*;

impl Stage4PanelState {
    /// ON tap (manual p.27): switches the whole Synth section off, or brings back the layers it
    /// had. Returns the layers that changed (`0` = A) with their new state.
    pub(super) fn synth_on_tap(&mut self) -> Vec<(usize, bool)> {
        let flags = [
            &mut self.synth_a_active,
            &mut self.synth_b_active,
            &mut self.synth_c_active,
        ];
        let before = flags
            .iter()
            .enumerate()
            .fold(0u8, |bits, (i, on)| bits | (u8::from(**on) << i));
        let after = if before != 0 {
            self.synth_ui.restore_layers = before;
            0
        } else {
            match self.synth_ui.restore_layers & 0b111 {
                0 => 0b001,
                bits => bits,
            }
        };
        let mut changed = Vec::new();
        for (i, flag) in flags.into_iter().enumerate() {
            let on = after & (1 << i) != 0;
            if *flag != on {
                *flag = on;
                changed.push((i, on));
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_brings_back_only_the_layers_that_were_on() {
        let mut s = Stage4PanelState::default();
        (s.synth_a_active, s.synth_b_active, s.synth_c_active) = (true, false, true);
        assert_eq!(s.synth_on_tap(), [(0, false), (2, false)]);
        assert_eq!(s.synth_on_tap(), [(0, true), (2, true)]);
        assert!(!s.synth_b_active);
    }

    #[test]
    fn a_section_that_never_played_starts_with_layer_a() {
        let mut s = Stage4PanelState::default();
        (s.synth_a_active, s.synth_b_active, s.synth_c_active) = (false, false, false);
        s.synth_ui.restore_layers = 0;
        assert_eq!(s.synth_on_tap(), [(0, true)]);
    }
}
