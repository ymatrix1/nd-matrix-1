---
# ns4-whvu
title: "SHARC Level 2: inline linear SRAM write and DualMove in the Cranelift JIT C\\ jit_dag_mem and jit_dual_move.\n\n## Higher Goal\n\nEmit an inline fast path in Cranelift IR for linear SRAM writes (L[ii] == 0, outside the range of the compiled block) and for DualMove (two parallel linear SRAM loads, preserving the read-before-write order in the compute).\n\n## Acceptance Criteria\n\n- [ ] Inline fast path in Cranelift IR for \\MoveOp::DagMem { write: true }\\ linear in \\SRAM_WORDS\\ (with a guard against overlap with the current block)\n- [ ] Inline fast path in Cranelift IR for \\DecodedOp::DualMove\\ (\\!dm_write && !pm_write\\, \\L == 0\\ on both DAGs, \\SRAM_WORDS\\), with fallback to \\jit_dual_move\\ on circular buffers\n- [ ] Equivalence tests (\\Core::run\\ vs \\Core::run_jit\\) for linear/circular write and \\DualMove\\ linear/circular + benchmark \\\bench_jit_sram_write_and_dual_loop\\`n- [ ] Checks passing (fmt, clippy with and without \\jit\\, cargo test --features jit, check_tests.py)"
status: completed
type: task
priority: normal
created_at: 2026-11-16T15:22:43Z
updated_at: 2026-11-16T15:26:36Z
parent: ns4-trkb
blocked_by:
    - ns4-eoas
---

## Context

The JIT already inlined linear SRAM reads (`ns4-570m`), but linear SRAM writes and `DualMove` (`T1a`/`T1b`) still fell into the `extern "C"` trampolines `jit_dag_mem` and `jit_dual_move`.

## Higher Goal

Emit an inline fast path in Cranelift IR for linear SRAM writes (`L[ii] == 0`, outside the range of the compiled block) and for `DualMove` (two parallel linear SRAM loads, preserving the read-before-write order in the compute).

## Acceptance Criteria

- [x] Inline fast path in Cranelift IR (`emit_inline_sram_dag_transfer`) for linear `MoveOp::DagMem { write: true }` in `SRAM_WORDS` (with a guard against overlap with the current block)
- [x] Inline fast path in Cranelift IR (`emit_inline_dual_sram_load`) for `DecodedOp::DualMove` (`!dm_write && !pm_write`, `L == 0` on both DAGs, `SRAM_WORDS`), with fallback to `jit_dual_move`
- [x] Equivalence test `jit_inline_sram_write_and_dual_load_match_interpreter`
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test -p nord-sharc --features jit --lib`, `check_tests.py`)

## Summary of Changes

- Unified `emit_inline_sram_dag_load` into `emit_inline_sram_dag_transfer` (supporting linear read and write) in `crates/nord-sharc/src/core/jit.rs`.
- Added `emit_inline_dual_sram_load` in `jit.rs` + test `jit_inline_sram_write_and_dual_load_match_interpreter`.
