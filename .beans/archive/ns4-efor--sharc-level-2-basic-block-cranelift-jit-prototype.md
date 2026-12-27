---
# ns4-efor
title: "SHARC Level 2: basic-block Cranelift JIT prototype C\\\\ of \\Core\\ for complex operations and keeping 100% parity with the interpreter.\n\n## Acceptance Criteria\n\n- [ ] Feature \\jit\\ in \\crates/nord-sharc/Cargo.toml\\ (\\cranelift-jit\\, \\cranelift-module\\, \\cranelift-native\\ optional, without affecting default builds)\n- [ ] Basic-block JIT compiler over \\DecodedOp\\ (direct lowering of \\Nop\\ and \\FixedAlu\\ add/sub/pass/logic + trampoline \\\extern \\C\\\\ for \\ComputeOp\\ and fallback to the interpreter)\n- [ ] State-by-state equivalence tests between \\Core::run\\ (interpreter) and \\Core::run_jit\\ in loops \\DO ... UNTIL\\, branches and compute\n- [ ] Benchmark \\\bench_jit_throughput\\ in \\--release --features jit\\ measuring the gain over the 83.25 Msteps/s of Level 1\n- [ ] Repo checks passing (fmt, clippy with and without \\jit\\, test, check_tests.py)\n\n## Out of Scope\n\n- Inline lowering of \\\float\\ 40-bit and \\Move\\/\\DualMove\\ (next PRs)\n- Static AOT (Level 3)"
status: completed
type: task
priority: normal
created_at: 2026-11-16T13:58:14Z
updated_at: 2026-11-16T14:04:03Z
parent: ns4-trkb
blocked_by:
    - ns4-h9tv
---

## Context

The samply profile after Level 1 (ns4-h9tv) showed ~55% of the time in the overhead of the interpreted loop (`Core::run`/`step`/`finish_step`) and ~39% in compute dispatch.

## Higher Goal

Implement an optional hybrid JIT backend (feature `jit` via `cranelift-jit`) in `crates/nord-sharc` that compiles basic blocks from `DecodedOp` to native code, calling `extern "C"` helpers of `Core` for complex operations and keeping 100% parity with the interpreter.

## Acceptance Criteria

- [x] Feature `jit` in `crates/nord-sharc/Cargo.toml` (`cranelift-codegen`, `cranelift-frontend`, `cranelift-jit`, `cranelift-module`, `cranelift-native` optional)
- [x] Basic-block JIT compiler over `DecodedOp` (inline lowering of `Nop` and `FixedAlu` add/sub/pass/and/or/xor + `extern "C"` trampolines for `FloatMul`/`ComputeOp`/`AV` + native auto-loop for `DO ... UNTIL LCE`)
- [x] State-by-state equivalence tests between `Core::run` and `Core::run_jit` (`DO ... UNTIL` loops, `AV` overflow and `ALUSAT`)
- [x] Benchmark `bench_jit_throughput` in `--release --features jit`: 161.06 Msteps/s (vs 83.25 Msteps/s of Level 1 and 44.78 Msteps/s of the baseline)
- [x] Checks passing (fmt, clippy with and without `jit`, test --features jit, check_tests.py)

## Out of Scope

- Inline lowering of 40-bit `float` and `Move`/`DualMove` (next PRs)
- Static AOT (Level 3)

## Summary of Changes

- Added the optional feature `jit` (Cranelift 0.116) in `crates/nord-sharc/Cargo.toml`.
- Created `crates/nord-sharc/src/core/jit.rs` with `JitEngine`, IR lowering of `FixedAlu`/`Nop`, auto-loop for `DO ... UNTIL LCE`, `Core::run_jit`, equivalence tests and `bench_jit_throughput`.
- Integrated range invalidation in `decode_cache::invalidate_sram_cache` and the necessary `pub(super)`/`pub(in crate::core)` visibility in `core/mod.rs`, `exec.rs`, `fixed_alu.rs`, `float_ops.rs`, `sysregs.rs`.
