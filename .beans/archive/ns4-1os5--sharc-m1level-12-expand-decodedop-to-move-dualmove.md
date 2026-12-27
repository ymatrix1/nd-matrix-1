---
# ns4-1os5
title: 'SHARC M1/Level 1+2: expand DecodedOp to Move, DualMove and Flow'
status: completed
type: task
priority: normal
created_at: 2026-11-16T14:05:00Z
updated_at: 2026-11-16T14:09:28Z
parent: ns4-trkb
blocked_by:
    - ns4-efor
---

## Context

`DecodedOp` already covered `ComputeOp` (`T2a`/`T2b`/`T2c`), `Nop` and `Idle`, but `Move`, `DualMove` (`T1a`/`T1b`) and `Flow` (`T8a`/`T9a`/`T9b`/`T11a`/`T11c`/`T12a`) still re-extracted fields via `bits(w, ...)` at run time.

## Higher Goal

Expand `DecodedOp` with structured variants (`MoveOp`, `DualMoveOp`, `FlowOp`) to eliminate runtime bit-slicing in the interpreter and expose these operands directly to the JIT/AOT.

## Acceptance Criteria

- [x] Structured variants `MoveOp`, `DualMoveOp` and `FlowOp` in `decode_cache.rs` with a single decode in `DecodedOp::from_insn`
- [x] Direct dispatch in `Core::step` via `exec_move_op`, `exec_dual_move_op` and `exec_flow_op`
- [x] JIT (`jit.rs`) support for `MoveOp::LoadImm` and unconditional `MoveOp::RegMove`
- [x] Unit tests for `MoveOp`/`DualMoveOp`/`FlowOp` and JIT vs interpreter equivalence
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test -p nord-sharc --features jit --lib`, `check_tests.py`)

## Out of Scope

- Inline lowering of DAGs/`DM`/`PM` in Cranelift IR

## Summary of Changes

- Added `DualMoveOp`, `FlowOp` and `MoveOp` in `crates/nord-sharc/src/core/decode_cache.rs` + unit tests.
- Added `exec_dual_move_op` (`dualmove.rs`), `exec_flow_op` (`branch.rs`) and `exec_move_op` (`moves.rs`), wired into `Core::step` (`exec.rs`).
- Added support for `MoveOp::LoadImm` and `MoveOp::RegMove` in the JIT (`jit.rs`) + test `jit_matches_interpreter_on_load_imm_and_add_block`.
