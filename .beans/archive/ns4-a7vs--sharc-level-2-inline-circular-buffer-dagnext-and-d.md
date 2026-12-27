---
# ns4-a7vs
title: "SHARC Level 2: inline circular buffer (dag_next) and direct FixedMult in the JIT C\\ jit_dual_move because of the circular buffer (L != 0).\n\n## Higher Goal\n\nEmit dag_next (circular buffer with L != 0 and B) directly in Cranelift IR in emit_inline_sram_dag_transfer and emit_inline_dual_sram_load, and call fixed_mult directly without re-decoding ComputeOp.\n\n## Acceptance Criteria\n\n- [ ] Helper \\\emit_dag_next_ir\\ in \\crates/nord-sharc/src/core/jit.rs\\ implementing \\Core::dag_next\\ in Cranelift IR (linear and circular)\\\n- [ ] Use of \\\emit_dag_next_ir\\ in \\\emit_inline_sram_dag_transfer\\ (post-modify) and \\\emit_inline_dual_sram_load\\ (removing the restriction \\L == 0\\)\\\n- [ ] Direct call \\jit_fixed_mult(core, op, n, x, y)\\ for \\ComputeOp::FixedMult\\ without re-decoding \\\raw_c\\\\n- [ ] Equivalence tests for positive/negative circular buffers (\\m >= 0\\ and \\m < 0\\) and measurement of \\\bench_jit_dsp_loop\\ in \\--release --features jit\\\\n- [ ] Checks passing (fmt, clippy with and without \\jit\\, cargo test --features jit, check_tests.py)"
status: completed
type: task
priority: normal
created_at: 2026-11-16T15:36:19Z
updated_at: 2026-11-16T15:41:58Z
parent: ns4-trkb
blocked_by:
    - ns4-odz6
---

Implemented branchless Cranelift IR circular DAG post-modify (emit_dag_next_ir) with MODE1.CBUFEN and I7/I15 CB7S/CB15S guard, plus direct jit_fixed_mult trampoline.

## Summary of Changes
- crates/nord-sharc/src/core/dag.rs: made MODE1_CBUFEN pub(super).
- crates/nord-sharc/src/core/jit.rs: added emit_dag_next_ir, wired circular DAG post-modify into emit_inline_sram_dag_transfer and emit_inline_dual_sram_load, added jit_fixed_mult trampoline for ComputeOp::FixedMult, and added jit_circular_dag_pos_and_neg_modify_matches_interp.
