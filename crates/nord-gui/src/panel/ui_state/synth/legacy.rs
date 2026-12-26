//! Bridge to the older `synth_*` fields of `Stage4PanelState`.
//!
//! `Stage4PanelState::apply_program` and the library loader still write those fields (they
//! describe Synth layer A). [`SynthUi::sync_legacy`] adopts a change made there into layer A of
//! the Synth UI, and returns the values the state fields should now hold, so both views agree.
