---
# ns4-h9tv
title: 'SHARC Level 1: baseline benchmark, decode cache and structured DecodedOp'
status: completed
type: task
priority: normal
created_at: 2026-11-16T13:38:33Z
updated_at: 2026-11-16T13:44:17Z
parent: ns4-trkb
---

## Context

The current interpreter of crates/nord-sharc (Core::step) did fetch, classify, word48 and bit-slicing on every executed instruction, limiting the throughput of sharc-ref/sharc-pass and without exposing a structured representation (M1) for a future JIT/AOT backend.

## Higher Goal

Speed up the SHARC core with a pre-decoded interpreter (Level 1) and structure the intermediate format (DecodedOp) so Levels 2 (JIT) and 3 (AOT) can reuse it, keeping 100% fidelity against the tests and the oracle.

## Acceptance Criteria

- [x] Reproducible baseline benchmark/measurement of steps/s on a synthetic DSP loop (release)
- [x] Per-PC decode cache in Core with automatic invalidation on writes to program/code memory
- [x] Initial structured representation (DecodedOp / ComputeOp) for the hot paths (compute, nop/idle, dispatch) used in the dispatch of Core::step
- [x] All nord-sharc tests and gates (fmt, clippy, test, check_tests.py) passing with a measurable gain in release

## Out of Scope

- Cranelift JIT backend (Level 2) and AOT translator (Level 3), which will be later beans on this base
- ARM emulator

## Summary of Changes

- Created crates/nord-sharc/src/core/decode_cache.rs with ComputeOp, DecodedOp and DecodeCache (4096 direct-mapped slots, lazy allocation, SRAM range invalidation in dm_write and O(1) by code_gen in load_isa/isa_resync).
- Refactored Core::step in exec.rs and finish_step in branch.rs to dispatch via DecodeCache/DecodedOp and avoid unnecessary alloc/cond_for on unconditional instructions (cond == 31).
- Added bench_step_throughput (#[ignore]) in exec.rs: 44.78 Msteps/s (baseline) -> 83.25 Msteps/s (+86% in release).
- Verified with cargo fmt, cargo clippy -p nord-sharc --all-targets --all-features -- -D warnings, cargo test -p nord-sharc --lib (287 passed) and python tools/check_tests.py (799/799 Rust).
