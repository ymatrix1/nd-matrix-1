//! UI state of the Synth area: per-layer control values, the display page machine, GROUP latches,
//! knob pick-up, and the queue of engine edits the bay sends after each frame.
//!
//! `Stage4PanelState::synth_ui` holds the struct. Logic is split by control family:
//! `buttons.rs` (button + SHIFT triggers), `dials.rs` (the three OLED dials), `knobs.rs` (pots with
//! pick-up), `legacy.rs` (the older `synth_*` fields of the panel state), `layer.rs` (values).

mod knobs;
mod layer;
mod legacy;
mod page;
mod pots;
mod sample_preset;

pub use knobs::Knob;
pub use layer::{Env, SynthLayerUi};

pub use page::SynthPage;
pub use pots::{Pots, FREQ_MAX, FREQ_MIN, GLIDE_MAX, LFO_MAX, LFO_MIN};

use crate::audio::SynthEdit;
use nord_panel::behaviour::Latch;

/// UI state for the Synth area.
#[derive(Debug, Clone)]
pub struct SynthUi {
    /// Focused layer `0..=2` (A, B, C): the one the dials, knobs and buttons edit.
    pub focus: usize,
    pub layers: [SynthLayerUi; 3],
    pub page: SynthPage,
    /// LIST view of the waveform dials (Shift+dial, manual p.29).
    pub list_view: bool,
    /// INFO screen of a sample (Shift+left dial).
    pub info_view: bool,
    /// Section ON button.
    pub section_on: bool,
    /// KB HOLD, shared by all layers (manual p.36).
    pub kb_hold: bool,
    /// SUSTPED of the section (Shift+Layer A): the layers follow the sustain pedal.
    pub sustped: bool,
    /// PSTICK of each layer (Shift+Layer B, manual p.28: for the selected layer): the layer
    /// follows the pitch stick. Read the focused layer's value with [`Self::pstick_on`].
    pub pstick: [bool; 3],
    /// PSTICK/RNG bend range of each layer in semitones (manual p.28), `1..=12`. Read the focused
    /// layer's value with [`Self::pstick_range_now`].
    pub pstick_range: [i8; 3],
    /// SECTION EDIT is active (manual p.43): every edit reaches all three layers, like GROUP.
    /// The bay copies `ProgramUi::section_edit_active()` here at the start of each frame.
    pub section_edit: bool,
    pub group_filter: Latch,
    pub group_lfo: Latch,
    pub group_arp: Latch,
    pub pots: Pots,
    /// Fractional dial clicks, kept between frames.
    pub dial_acc: [f32; 3],
    out: Vec<SynthEdit>,
}

impl Default for SynthUi {
    fn default() -> Self {
        Self::new()
    }
}

impl SynthUi {
    pub fn new() -> Self {
        let layers: [SynthLayerUi; 3] = Default::default();
        let mut pots = Pots::default();
        pots.reset(&layers[0]);
        Self {
            focus: 0,
            layers,
            page: SynthPage::default(),
            list_view: false,
            info_view: false,
            section_on: true,
            kb_hold: false,
            sustped: false,
            pstick: [true; 3],
            pstick_range: [nord_core::engine::PSTICK_DEFAULT_RANGE as i8; 3],
            section_edit: false,
            group_filter: Latch::default(),
            group_lfo: Latch::default(),
            group_arp: Latch::default(),
            pots,
            dial_acc: [0.0; 3],
            out: Vec::new(),
        }
    }

    /// Edits queued since the last call (the bay sends them to the DSP thread).
    pub fn take_edits(&mut self) -> Vec<SynthEdit> {
        std::mem::take(&mut self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_the_edits_empties_the_queue() {
        let mut s = SynthUi::new();
        s.apply_sample_preset(0, None);
        assert!(!s.take_edits().is_empty());
        assert!(s.take_edits().is_empty());
    }
}
