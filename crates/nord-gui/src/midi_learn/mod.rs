//! MIDI learn in the app: the controls that can be bound ([`targets`]) and the shared state the
//! MIDI thread and the UI use ([`LearnHub`]). Mapping rules: `nord_core::midi_learn`.
//!
//! In the app nothing here runs on the audio thread: a bound message becomes the same
//! `AudioCommand` the on-screen control sends. A plugin gets its MIDI on the audio thread and
//! applies it there through an [`AudioLink`].

mod hub;
mod link;
pub mod targets;

pub use hub::LearnHub;
pub use link::AudioLink;
