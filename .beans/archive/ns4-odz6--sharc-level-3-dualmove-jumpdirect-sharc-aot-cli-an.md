---
# ns4-odz6
title: 'SHARC Level 3: DualMove, JumpDirect, sharc-aot CLI and rustc -O benchmark'
status: completed
type: task
priority: normal
created_at: 2026-11-16T15:28:47Z
updated_at: 2026-11-16T15:32:33Z
parent: ns4-trkb
blocked_by:
    - ns4-whvu
---

## Context

The AOT prototype (`ns4-eoas`) already transpiled `DO ... UNTIL` loops, `FixedAlu`, `fast_float` and `DagMem` to Rust, but lacked support for `DualMove`, `JumpDirect`, the `sharc-aot` CLI binary and a real measurement compiled with `rustc -O`.

## Higher Goal

Complete `DualMove` and `JumpDirect` support in the AOT transpiler, add the `sharc-aot` binary and measure the AOT code compiled with `rustc -O`.

## Acceptance Criteria

- [x] Support for `DecodedOp::DualMove` and `FlowOp::JumpDirect` (state machine `match pc`) in `crates/nord-sharc/src/core/aot.rs`
- [x] CLI binary `sharc-aot` in `crates/nord-sharc/src/bin/sharc_aot.rs` + registration in `Cargo.toml` + unit tests
- [x] Benchmark `bench_aot_rustc_o3_throughput` compiling and running the generated AOT code with `rustc -O` (LLVM Scalar Evolution collapsed the 600M-step loop to 2.5 us)
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test --features jit --all-targets`, `check_tests.py`)

## Summary of Changes

- Expanded `crates/nord-sharc/src/core/aot.rs` with `DualMove`, `JumpDirect` (`cond_expr_rust` + `match pc`), test `aot_emits_dual_move_and_jump_direct_state_machine` and `bench_aot_rustc_o3_throughput`.
- Created `crates/nord-sharc/src/bin/sharc_aot.rs` and registered it in `crates/nord-sharc/Cargo.toml`.
