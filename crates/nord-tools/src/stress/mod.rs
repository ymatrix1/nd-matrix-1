//! Stress validation of the native engine over factory programs: seeded MIDI scripts (fast
//! repeats, sustain pedal, pitch bend, mod wheel, program changes while notes sound), rendered at
//! several host rates and block sizes and checked for non-finite samples, limiter use, block size
//! and rate dependence, stuck notes, panics, allocations and block time
//! (`crates/nord-tools/src/bin/stress_sweep.rs`, `docs/research/stress-sweep.md`).
//!
//! Offline tooling: allocates freely outside the measured audio calls. Numbers only: no audio,
//! firmware or sample content leaves the tool. Every threshold is a tool convention (ASSUMED).

pub mod alloc;
pub mod check;
pub mod render;
pub mod script;
