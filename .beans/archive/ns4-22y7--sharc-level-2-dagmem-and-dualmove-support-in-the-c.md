---
# ns4-22y7
title: 'SHARC Level 2: DagMem and DualMove support in the Cranelift JIT + DSP benchmark'
status: completed
type: task
priority: normal
created_at: 2026-11-16T14:10:41Z
updated_at: 2026-11-16T14:13:41Z
parent: ns4-trkb
blocked_by:
    - ns4-1os5
---

## Context

The Cranelift JIT (`ns4-efor` + `ns4-1os5`) already compiled `DO ... UNTIL` loops with `Compute`, `Nop`, `LoadImm` and `RegMove`, but real DSP audio loops use `DagMem` (`DM`/`PM` with DAGs/circular buffers) and `DualMove` (MAC + 2 parallel loads).

## Higher Goal

Enable blocks and loops containing `MoveOp::DagMem` (unconditional, SISD) and `DualMoveOp` in the Cranelift JIT, with exact handling of `Fault` and self-invalidation, plus a benchmark on a MAC/dot-product style loop.

## Acceptance Criteria

- [x] Support for `MoveOp::DagMem` (unconditional, SISD) and `DecodedOp::DualMove` (SISD) in the Cranelift JIT (`jit.rs`)
- [x] Safe handling of `Fault` (return to the interpreter at the exact PC of the fault) and checking for writes into code (`code_modified`)
- [x] State-by-state equivalence tests (`Core::run` vs `Core::run_jit`) for a `DualMove` dot-product with circular buffers
- [x] Benchmark `bench_jit_dsp_loop` in `--release --features jit`: `14.71` -> `21.16 Msteps/s` (+44%)
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test -p nord-sharc --features jit --lib`, `check_tests.py`)

## Summary of Changes

- Added `jit_dag_mem` and `jit_dual_move` in `crates/nord-sharc/src/core/jit.rs` with `early_exit` for `Fault` and `code_modified`.
- Added `jit_matches_interpreter_on_dual_move_dot_product_loop` and `bench_jit_dsp_loop` in `jit.rs`.
