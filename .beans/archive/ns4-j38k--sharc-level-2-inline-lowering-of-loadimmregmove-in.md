---
# ns4-j38k
title: |-
    SHARC Level 2: inline lowering of LoadImm/RegMove in the JIT and --jit flag in sharc-run C\ in the Cranelift JIT, and the CLI binaries did not yet expose a way to invoke Core::run_jit.

    ## Higher Goal

    Eliminate extern \C\ calls for LoadImm (R/I/M/L) and RegMove (R->R) in the JIT and add Core::run_auto + --jit flag in sharc-run.

    ## Acceptance Criteria

    - [ ] Inline lowering in Cranelift IR for MoveOp::LoadImm (ureg 0..64: R/I/M/L) and MoveOp::RegMove (R->R preserving fx)
    - [ ] Core::run_auto(&mut self, max_steps) available with and without the jit feature
    - [ ] --jit flag in sharc-run + parsing/execution unit test
    - [ ] Equivalence tests for LoadImm (R/I/M/L) and RegMove in the JIT
    - [ ] Checks passing (fmt, clippy with and without jit, cargo test --features jit, check_tests.py)
status: completed
type: task
priority: normal
created_at: 2026-11-16T14:15:09Z
updated_at: 2026-11-16T14:17:38Z
parent: ns4-trkb
blocked_by:
    - ns4-22y7
---

## Context

`LoadImm` and `RegMove` still called `extern "C"` trampolines in the Cranelift JIT, and the CLI binaries did not yet expose a way to invoke `Core::run_jit`.

## Higher Goal

Eliminate `extern "C"` calls for `LoadImm` (`R`/`I`/`M`/`L`) and `RegMove` (`R -> R`) in the JIT and add `Core::run_auto` + `--jit` flag in `sharc-run`.

## Acceptance Criteria

- [x] Inline lowering in Cranelift IR for `MoveOp::LoadImm` (`ureg 0..64`: `R`/`I`/`M`/`L`) and `MoveOp::RegMove` (`R -> R` preserving `fx.tag` and `fx.lo`)
- [x] `Core::run_auto(&mut self, max_steps)` available with and without the `jit` feature
- [x] `--jit` flag in `sharc-run`
- [x] Test `jit_inline_load_imm_iml_and_reg_move_preserve_state`
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test -p nord-sharc --features jit --all-targets`, `check_tests.py`)

## Summary of Changes

- Inline lowering of `LoadImm` (`R`/`I`/`M`/`L`) and `RegMove` (`R -> R`) in `crates/nord-sharc/src/core/jit.rs`.
- Added `Core::run_auto` in `crates/nord-sharc/src/core/mod.rs` and `pub(super) tag` in `float_ops.rs`.
- Added the `--jit` flag in `crates/nord-sharc/src/bin/sharc_run.rs`.
