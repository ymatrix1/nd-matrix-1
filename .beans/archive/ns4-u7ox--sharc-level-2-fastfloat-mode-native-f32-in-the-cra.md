---
# ns4-u7ox
title: "SHARC Level 2: fast_float mode (native f32) in the Cranelift JIT + --fast-float C\\ (jit_float_mul) was the main remaining bottleneck in the JIT (161.06 Msteps/s).\n\n## Higher Goal\n\nAdd an opt-in mode \\\fast_float: bool\\ in \\Core\\ (and flag \\--fast-float\\ in \\sharc-run\\) that emits \\\fmul\\/\\\fadd\\/\\\fsub\\ \\\f32\\ native in Cranelift IR in the JIT, keeping the exact 40-bit mode as the default.\n\n## Acceptance Criteria\n\n- [ ] Field \\pub fast_float: bool\\ in \\Core\\ (default \\\false\\) used in the cache key of \\JitEngine\\`n- [ ] Inline lowering in Cranelift IR of \\FloatMul\\ (\\"
status: completed
type: task
priority: normal
created_at: 2026-11-16T14:56:29Z
updated_at: 2026-11-16T14:58:51Z
parent: ns4-trkb
blocked_by:
    - ns4-j38k
---

## Context

In the samply profile, the 40-bit float emulation via `extern "C"` (`jit_float_mul`) was the main remaining bottleneck in the JIT (`161.06 Msteps/s`).

## Higher Goal

Add an opt-in `fast_float: bool` mode in `Core` (and a `--fast-float` flag in `sharc-run`) that emits native `f32` `fmul`/`fadd`/`fsub` in Cranelift IR in the JIT, keeping the exact 40-bit mode as the default.

## Acceptance Criteria

- [x] Field `pub fast_float: bool` in `Core` (default `false`) used in the `JitEngine` cache key
- [x] Inline lowering in Cranelift IR of `FloatMul` (`0x30`) and `FloatAlu` `FADD`/`FSUB` (`0x81`/`0x82`) when `fast_float == true`, updating `flags.az`, `flags.an`, `flags.av`, `flags.ai`, `flags.as_`, `fx.lo` and `AF` (`sys.astat_extra[0]`)
- [x] `--fast-float` flag in `sharc-run`
- [x] Test `jit_fast_float_matches_interpreter_on_normal_f32_ops` + `bench_jit_fast_float_throughput` in `--release --features jit`: **769.00 Msteps/s** (**17.17x** over the 44.78 Msteps/s baseline)
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test -p nord-sharc --features jit --lib`, `check_tests.py`)

## Summary of Changes

- Added `pub fast_float: bool` in `Core` (`mod.rs`) and the `--fast-float` flag in `sharc_run.rs`.
- Added `emit_fast_float_op` and the key `(start_pc, loop_end, simd, fast_float)` in `crates/nord-sharc/src/core/jit.rs`.
- Added `jit_fast_float_matches_interpreter_on_normal_f32_ops` and `bench_jit_fast_float_throughput`.
