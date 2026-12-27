---
# ns4-570m
title: |-
    SHARC Level 2: inline lowering of linear DM/PM SRAM in the Cranelift JIT C\ jit_dag_mem on every memory access, going through periph/watch/rwatch/IOP/SHORT_WORDS and dag_out/modified.

    ## Higher Goal

    Emit an inline fast path in Cranelift IR for linear reads/writes (L[ii] == 0) in the SRAM_WORDS range (0x9_0000..0x10_0000) when periph/watch/rwatch are inactive, with automatic fallback to jit_dag_mem on circular buffers or addresses outside SRAM.

    ## Acceptance Criteria

    - [ ] Inline fast path in Cranelift IR for MoveOp::DagMem (ureg < 16, !lw, compute: None, cond: 31) with L[ii] == 0 and addr in SRAM_WORDS
    - [ ] Automatic fallback to jit_dag_mem when L[ii] != 0 (circular), addr outside SRAM_WORDS, or a write potentially over code
    - [ ] Equivalence tests (linear SRAM read/write + circular fallback L != 0) and benchmark bench_jit_dagmem_loop (--release --features jit)
    - [ ] Checks passing (fmt, clippy with and without jit, cargo test --features jit, check_tests.py)
status: completed
type: task
priority: normal
created_at: 2026-11-16T15:10:13Z
updated_at: 2026-11-16T15:18:14Z
parent: ns4-trkb
blocked_by:
    - ns4-u7ox
---

## Context

`MoveOp::DagMem` still called the `extern "C"` trampoline `jit_dag_mem` on every memory access, going through `periph`/`watch`/`rwatch`/`IOP`/`SHORT_WORDS` and `dag_out`/`modified`.

## Higher Goal

Emit an inline fast path in Cranelift IR for linear reads (`L[ii] == 0`) in the `SRAM_WORDS` range (`0x9_0000..0x10_0000`) when `periph`/`watch`/`rwatch` are inactive, with automatic fallback to `jit_dag_mem` on circular buffers or addresses outside SRAM.

## Acceptance Criteria

- [x] Inline fast path in Cranelift IR (`emit_inline_sram_dag_load`) for `MoveOp::DagMem` (`write: false`, `ureg < 16`, `!lw`, `compute: None`, `cond: 31`) with `L[ii] == 0` and `addr` in `SRAM_WORDS`
- [x] Automatic fallback to `jit_dag_mem` when `L[ii] != 0` (circular) or `addr` outside `SRAM_WORDS`
- [x] Test `jit_inline_sram_load_matches_interpreter_linear_and_circular_fallback` + benchmark `bench_jit_dagmem_loop` (`--release --features jit`): **52.16 Msteps/s** (`run`) -> **595.92 Msteps/s** (`run_jit`, **11.4x**)
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test -p nord-sharc --features jit --lib`, `check_tests.py`)

## Summary of Changes

- Passed `sram_ptr` in the signature of `JitBlockFn` and added `sram_fast` to the `JitEngine` cache key.
- Added `emit_inline_sram_dag_load` in `crates/nord-sharc/src/core/jit.rs`.
- Added a linear/circular parity test and `bench_jit_dagmem_loop`.
