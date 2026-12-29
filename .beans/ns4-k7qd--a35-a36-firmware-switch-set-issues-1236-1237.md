---
# ns4-k7qd
title: 'A:35 and A:36: flip the firmware synth switches they need (issues 1236, 1237)'
status: in-progress
type: task
priority: high
created_at: 2026-12-26T09:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
[factory-bug-programs-vs-lle-w14](../docs/research/factory-bug-programs-vs-lle-w14.md): every layer of both programs matches the LLE to 0.1 to 0.6 dB of colour with `fw-fm`, `filter-drive`, `stage3`, `lfo-unipolar` (PR 1595), `fw-cutoff`, `stage-unison`, `fw-lfo-gen` and `--synth-p oracle-rows`.

## Higher Goal
The two reported programs sound like the firmware by default.

## Acceptance Criteria
- [ ] 384 program sweep per switch for `stage-unison`, `fw-lfo-gen`, `oracle-rows`
- [ ] Owner decides `fw-cutoff` and `oracle-rows` (hardware clips)
- [ ] Flips land with opt-outs and a decision file

## Out of Scope
The four switches of PR 1595.

## Summary of Changes
2026-12-26: `fw-lfo-gen` is the default ([D1678a](../docs/decisions/D1678a-firmware-lfo-generator-by-default.md)), after a 384 program sweep and an LLE comparison of the 98 programs it changes ([fw-lfo-gen-default](../docs/research/fw-lfo-gen-default.md)).
`stage-unison` compared over the factory bank and proposed as default with an OS update file ([stage-unison-default](../docs/research/stage-unison-default.md)). Left: the owner's decision on `fw-cutoff` and `oracle-rows`.
2026-12-27: `oracle-rows` sweep done ([synth-p-oracle-rows-sweep](../docs/research/synth-p-oracle-rows-sweep.md); `program_sweep` takes `--synth-p` now). The first criterion stays open until the `stage-unison` sweep is confirmed against it.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. fw-cutoff and oracle-rows, with hardware clips.
