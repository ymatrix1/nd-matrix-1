//! The vendored editor state a host restores (issue #994).

use nih_plug::params::persist::PersistentField;
use nih_plug_egui::EguiState;
use std::sync::Arc;

/// The open window reads this to take the restored size (`editor.rs` of `nih_plug_egui`).
#[test]
fn a_restored_size_is_stored_and_flagged_once() {
    let state = EguiState::from_size(1280, 820);
    assert!(!state.take_restored(), "nothing restored yet");
    let saved = Arc::into_inner(EguiState::from_size(900, 600)).expect("one owner");
    state.set(saved);
    assert_eq!(state.size(), (900, 600));
    assert!(state.take_restored());
    assert!(!state.take_restored());
}
