---
# ns4-lk7q
title: 'Native arpeggiator: the late first key as the ARM plays it'
status: completed
type: task
priority: normal
created_at: 2026-12-27T00:30:00Z
updated_at: 2026-12-27T01:30:00Z
---

## Context
The ARM plays a grid step a first key missed by less than 10 ms (`docs/research/arp-late-key.md`). The native engine did not. michaelbrac-code first reported the behaviour in pull request 1568.

## Higher Goal
The native core behaves like the firmware.

## Acceptance Criteria
- [x] 240 ticks, strict, Up, Down, Up/Down, Random, Poly, Pattern, KB Sync, Master Clock; not Gate
- [x] A tool check compares the record the Rust test reads with the running ARM
- [x] On by default with a `--legacy-synth-arp-late-key` opt-out; `render_hash` unchanged

## Out of Scope
The Poly key add during step index 0; running the KB Sync grid while no key is held.

## Summary of Changes
`synth/arp_late_key.rs` and its record `arp_late_key.csv`, the default flip (D1799, `--legacy-synth-arp-late-key`), `tools/arm_arp_late_key.py --check`, spec and research note.
