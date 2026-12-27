//! MIDI learn in the app: the controls that can be bound ([`targets`]) and the shared state the
//! MIDI thread and the UI use ([`LearnHub`]). Mapping rules: `nord_core::midi_learn`.
//!
//! Nothing here runs on the audio thread. A bound message becomes the same `AudioCommand` the
//! on-screen control sends.

mod hub;
pub mod targets;

pub use hub::LearnHub;
