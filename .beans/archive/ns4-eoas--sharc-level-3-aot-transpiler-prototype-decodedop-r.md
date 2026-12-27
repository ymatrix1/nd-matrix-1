---
# ns4-eoas
title: "SHARC Level 3: AOT transpiler prototype DecodedOp -> Rust C\\ and dead flag updates still limit the JIT ceiling.\n\n## Higher Goal\n\nCreate an AOT transpiler prototype (Level 3) in \\crates/nord-sharc/src/core/aot.rs\\ that converts regions of \\DecodedOp\\ (including loops \\DO ... UNTIL LCE\\) into Rust code that \\\rustc\\/LLVM can optimize (with option \\\fast_float\\).\n\n## Acceptance Criteria\n\n- [ ] Module \\crates/nord-sharc/src/core/aot.rs\\ with \\AotOptions\\ and \\Core::emit_aot_rust(start_pc, max_insns, opts)\\`n- [ ] AOT lowering for \\Nop\\, \\FixedAlu\\, \\FloatMul\\/\\FloatAlu\\ (\\\fast_float\\ native or helper), \\LoadImm\\, \\RegMove\\, \\DagMem\\ and \\FlowOp::DoUntilCounter\\ (\\\for _ in 0..count\\) / \\Return\\`n- [ ] Unit tests validating the Rust code generation for loops \\DO ... UNTIL\\, \\DagMem\\ and \\\fast_float\\`n- [ ] Checks passing (fmt, clippy with and without \\jit\\, cargo test --features jit, check_tests.py)"
status: completed
type: task
priority: normal
created_at: 2026-11-16T15:19:33Z
updated_at: 2026-11-16T15:21:29Z
parent: ns4-trkb
blocked_by:
    - ns4-570m
---

## Context

Levels 1 (`DecodeCache` + `DecodedOp`) and 2 (`Cranelift JIT`) sped up loops from 44.78 to 595-769 Msteps/s, but `extern "C"` calls and dead flag updates still limit the JIT ceiling.

## Higher Goal

Create an AOT transpiler prototype (Level 3) in `crates/nord-sharc/src/core/aot.rs` that converts regions of `DecodedOp` (including `DO ... UNTIL LCE` loops) into Rust code that `rustc`/LLVM can optimize (with a `fast_float` option).

## Acceptance Criteria

- [x] Module `crates/nord-sharc/src/core/aot.rs` with `AotOptions` and `Core::emit_aot_rust(start_pc, max_insns, opts)`
- [x] AOT lowering for `Nop`, `FixedAlu`, `FloatMul`/`FloatAlu` (native `fast_float` or `float_mul_public`), `LoadImm`, `RegMove`, `DagMem` and `FlowOp::DoUntilCounter` (`for _ in 0..count`) / `Return`
- [x] Unit test `aot_emits_rust_for_do_loop_with_sram_load_add_and_fast_float`
- [x] Checks passing (`fmt`, `clippy` with and without `jit`, `cargo test -p nord-sharc --features jit --lib`, `check_tests.py`)

## Summary of Changes

- Created `crates/nord-sharc/src/core/aot.rs` and exposed `AotOptions` + `Core::emit_aot_rust` in `crates/nord-sharc/src/core/mod.rs`.
