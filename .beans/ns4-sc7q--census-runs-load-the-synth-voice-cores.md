---
# ns4-sc7q
title: LLE census runs load the synth voice cores
status: completed
type: bug
priority: normal
created_at: 2026-12-29T00:00:00Z
updated_at: 2026-12-29T00:00:00Z
parent: ns4-tg1t
---

## Context
On `main` @ `abb9d22e` the census still reads sample A, B and B+C as silent at the host. Under the firmware routing the SY frame goes only to the synth cores, which `sy-key` does not load.

## Higher Goal
A census row that reads silent is a fault of the engine, not of the harness.

## Acceptance Criteria
- [x] Opt-in `lle_golden --synth-cores`; pinned scenarios unchanged.
- [x] The census passes it on the firmware routing; sample A, B and B+C are host audible.
- [x] Siblings checked: synth lanes (Dance Lead gained voices), organ lanes (unchanged).

## Out of Scope
Sample level parity with each program's own sample; default changes.

## Summary of Changes
`golden/synth_cores.rs`, the CLI flag, the census harness, [lle-census-synth-cores](../docs/research/lle-census-synth-cores.md), census rerun and data.
