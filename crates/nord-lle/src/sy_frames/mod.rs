//! SY frame words of one sample voice against the native engine's decoder and resampler (bean
//! `ns4-lla7`, `docs/research/sy-frames-native.md`).
//!
//! | Module | Content |
//! |---|---|
//! | `capture` | the voice record and the frame words after each SY audio interrupt |
//! | `compare` | the native prediction of those words and the error report |
//! | `fixture` | a synthetic packed stroke, no vendor audio |

mod capture;
mod compare;
mod fixture;
mod run;
#[cfg(test)]
mod support;

pub use capture::{Interrupt, VoiceTap};
pub use compare::{compare, native_step, Native, Report};
pub use fixture::{splice_stroke, synthetic_payload, FIXTURE_FRAMES};
pub use run::{run, Note, Outcome};
