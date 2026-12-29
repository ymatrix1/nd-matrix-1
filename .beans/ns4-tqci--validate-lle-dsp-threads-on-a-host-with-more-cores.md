---
# ns4-tqci
title: 'Validate --dsp-threads on a host with more cores'
status: todo
type: task
priority: normal
created_at: 2026-12-24T11:55:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
`lle_engine_run --dsp-threads` runs the DSP passes of a tick in parallel. It is opt-in (default 1). With `--fx-routing firmware` no speedup is validated: 1.2x to 1.4x in one set of sessions and none in another, both on 4 vCPU shared containers ([threaded-bus](../docs/research/threaded-bus.md) s6.2).

## Higher Goal
Know whether threads shorten the oracle runs, so they can be recommended, changed or removed.

## Acceptance Criteria
- [ ] Time and digest for 1, 2, 4 and 8 threads, `interp` and `uop`, at least 3 runs each, on a dedicated host with 8 or more physical cores
- [ ] The same for the default routing
- [x] Independent 1 thread processes run side by side, to separate the host cost from the pool cost
- [x] The measured ceiling compared with the critical path (PNO core 1 alone)
- [ ] Spec and D1469 updated with the verdict: recommend, keep as an option, or remove

## Out of Scope
Real time. Splitting the PNO core 1 window dependency.

2026-12-26 sweep: left: all five criteria; [threaded-bus](../docs/research/threaded-bus.md) s6.2 has 4 vCPU runs only. Needs a host with 8 or more physical cores.

2026-12-26: 1, 2, 4 and 8 threads timed on a 16-core host, both engines and both routings, with side-by-side processes and the node-time ceiling ([pc-bean-items](../docs/research/pc-bean-items.md) s4). Digests identical. The host was loaded, so the dedicated-host criterion and the verdict stay open.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner's PC, DAW or private files.** Timing matrix and verdict need a dedicated, unloaded host with 8 or more physical cores (cloud container has 4).

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Timing matrix on a quiet host with 8 or more cores.
