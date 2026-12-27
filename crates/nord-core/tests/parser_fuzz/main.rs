//! Deterministic mutation fuzzing of the parsers that read user files (`CBIN` presets and
//! programs, `.ns4b` archives, `.nsmp4`, `.npno`), on synthetic fixtures only.
//!
//! Each case is a seeded mutation of a valid fixture. It fails on a panic (which includes out of
//! range slicing and arithmetic overflow, both checked in test builds) or on one allocation
//! larger than [`alloc::limit`] of the input.
//! `NS4_FUZZ_ITERS` raises the case count for a long local run.

mod alloc;
mod archives;
mod cbin_files;
mod mutate;
mod regressions;
mod samples;
