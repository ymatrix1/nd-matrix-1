//! Offline click and cut detector with its stress scenarios (`docs/specs/click-detector.md`).
//! Allocates freely: it runs on rendered buffers, never on the audio path.

pub mod detect;
pub mod stress;
