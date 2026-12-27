---
# ns4-rtsc
title: 'Opt-in real-time scheduling policy for the LLE threads'
status: completed
type: task
priority: normal
created_at: 2026-11-28T15:00:00Z
updated_at: 2026-12-26T23:30:00Z
parent: ns4-lle3
---

## Context
The pass scheduler (`runner/pass_sched`) runs one spinning thread per SHARC core plus the coordinator, synchronized every pass (46.08 us budget). OS scheduling jitter lands directly on the barrier.

## Higher Goal
Real-time exact emulation on Windows without scheduling jitter eating the pass budget.

## Acceptance Criteria
- [x] `RtPolicy`, `apply_to_current_thread` returning a reverting `RtGuard`, `SchedBackend` with Win32, no-op and fake backends
- [x] Affinity plan (own logical processor per thread, first two reserved, SMT-aware, coordinator first); nothing raised when the threads do not fit
- [x] Off by default (`NS4_RT_SCHED=1`); results never depend on it
- [x] Wake-up latency helper with deadlines and percentiles
- [x] Research note and spec rows
- [x] Wire `apply_if_enabled` into `pass_sched::run_ticks_with` (worker closure and coordinator loop)
- [x] Measure wake-up latency on Windows with and without the policy and record it as EMPIRICAL

## Out of Scope
Linux backend, processor groups above 64 logical processors, SMT detection.

## Summary of Changes
`crates/nord-sharc/src/runner/rt_sched/`, `docs/research/windows-rt-scheduling.md`, `docs/specs/sharc-core.md`.

2026-12-23: wired into `pass_sched::run_ticks_with` (opt-in, `NS4_RT_SCHED=1`). Open: the Windows latency measurement (owner's machine).

2026-12-26 sweep: left: the Windows wake-up latency measurement; [windows-rt-scheduling](../../docs/research/windows-rt-scheduling.md) still records no number.

2026-12-26: wake-up latency measured on Windows with and without the policy ([pc-bean-items](../../docs/research/pc-bean-items.md) s5, EMPIRICAL). Pinned threads landed on SMT siblings.

2026-12-26 closed: every criterion is ticked; the Windows latency figures are in [pc-bean-items](../../docs/research/pc-bean-items.md) section 5.
